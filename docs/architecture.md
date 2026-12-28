# 架构与实现

[返回文档首页](README.md)

## 编译流程

命令行用 `compiler-frontend` 解析 `.mini` 文件，`compute!` 过程宏用 `compiler-dsl` 解析 Rust 提供的 Token 流。两个入口生成同一种 AST，再调用 `compiler_core::optimized_ir` 完成 Lowering、校验和优化。也可以手工构造 AST。

```text
AST → Lowering → 原始 IR → 常量折叠 → 代数化简 → CSE → 死代码消除
  ↓ 优化完成
优化后 IR
  ├─ 解释器 → Vec<i64>
  └─ LLVM IR → 目标文件 + runtime.o → cc → 可执行文件
```

| 文件 | 职责 |
| --- | --- |
| [grammar.js](../tree-sitter-mini/grammar.js) | 定义语句、表达式优先级和词法规则，生成 Tree-sitter 解析器 |
| [scanner.c](../tree-sitter-mini/src/scanner.c) | 识别嵌套块注释 |
| [syntax.rs](../crates/compiler-frontend/src/syntax.rs) | 将完整的 CST 语句转换为共享 AST，校验整数 |
| [semantics.rs](../crates/compiler-frontend/src/semantics.rs) | 将变量引用关联到当前可见的声明 |
| [diagnostic.rs](../crates/compiler-frontend/src/diagnostic.rs) | 记录诊断类别、源码范围和消息，提供命令行格式化 |
| [compiler-dsl](../crates/compiler-dsl/src/lib.rs) | 使用 `syn` 解析过程宏输入 |
| [compiler-macro](../crates/compiler-macro/src/lib.rs) | 在编译期解释执行 IR 并生成输出向量 |
| [compiler-llvm](../crates/compiler-llvm/src/lib.rs) | 生成 LLVM IR、目标文件和本机可执行文件 |
| [runtime/lib.rs](../crates/compiler-llvm/runtime/lib.rs) | 将有符号整数格式化为十进制并输出 |
| [runtime/linux_x86_64.rs](../crates/compiler-llvm/runtime/linux_x86_64.rs) | 实现 Linux x86-64 的启动、标准输出和退出 |
| [mini-compiler](../crates/compiler-llvm/src/main.rs) | 读取源码文件、报告错误并调用 LLVM 后端 |
| [pipeline.rs](../crates/compiler-core/examples/pipeline.rs) | 构造示例 AST、运行整个流程并比较输出 |
| [src/ast.rs](../crates/compiler-core/src/ast.rs) | 定义表达式、语句和程序 |
| [src/ir.rs](../crates/compiler-core/src/ir.rs) | 定义 SSA 值、操作、指令和文本输出 |
| [src/lowering.rs](../crates/compiler-core/src/lowering.rs) | 解析变量绑定并从 AST 生成 IR |
| [src/verifier.rs](../crates/compiler-core/src/verifier.rs) | 检查指令和 SSA 引用是否合法 |
| [src/passes/mod.rs](../crates/compiler-core/src/passes/mod.rs) | 定义 Pass 接口，编排执行和校验 |
| [src/passes/constant_folding.rs](../crates/compiler-core/src/passes/constant_folding.rs) | 预计算常量运算 |
| [algebraic.rs](../crates/compiler-core/src/passes/algebraic.rs) | 用已有的 SSA 值替换可化简的表达式 |
| [cse.rs](../crates/compiler-core/src/passes/cse.rs) | 复用已计算的纯表达式 |
| [rewrite.rs](../crates/compiler-core/src/passes/rewrite.rs) | 更新后续操作数并移除已替换的定义 |
| [src/passes/dce.rs](../crates/compiler-core/src/passes/dce.rs) | 删除对输出无贡献的指令 |
| [src/interpreter.rs](../crates/compiler-core/src/interpreter.rs) | 按顺序执行 IR 并收集输出 |

## 源码 → AST

Tree-sitter 按下列规则构造具体语法树（CST），保留行注释和嵌套块注释。转换为 AST 时跳过注释。花括号表示重复零次或多次，方括号表示可选。

```text
program    = { statement ";" }
statement  = "let" identifier "=" expression | "print" "(" expression ")"
expression = product { "+" product }
product    = atom { ("*" | "/") atom }
atom       = [ "-" ] integer | identifier | "input" "(" ")" | "(" expression ")"
```

`print` 在语句开头表示输出，`input()` 表示读取输入。两者都能作为变量名。乘除法比加法优先，同级运算左结合。负号只用于整数字面量。整数支持十进制、十六进制、八进制、二进制、下划线和可选的 `i64` 后缀。

### 编译与编辑器接口

- `compiler_frontend::parse(source)` 供编译器使用。只要有诊断就返回 `Err(Vec<Diagnostic>)`，阻止不完整程序进入 IR。
- `compiler_frontend::analyze(source, None)` 返回 CST、部分 AST、引用关系和按位置排序的诊断。含语法错误的语句会被跳过，后续完整语句仍可分析。整数转换失败的语句不进入 AST。名称解析独立遍历 CST，在分析完初始化表达式之后才登记新绑定，因此同名声明右侧可以引用上一条声明。
- 编辑后先用 `Tree::edit` 将旧树的位置更新到新源码，再调用 `analyze(new_source, Some(&old_tree))`。Tree-sitter 可复用未改变的子树，AST 转换和名称解析仍按文件重新执行。

共享 AST 也用于过程宏和手工构造的程序。文本前端把位置信息保存在 CST、引用关系和诊断中。`Span` 采用从 0 开始的 UTF-8 字节半开区间。命令行通过 `Diagnostic::render` 显示从 1 开始的行号和字符列号。

## AST → IR

`Program` 包含一组 `Stmt`，语句支持 `Let` 和 `Print`。表达式 `Expr` 支持 `Number`、`Input`、`Var`、`Add`、`Mul` 和 `Div`。二元表达式用 `Box<Expr>` 表达递归结构。例如 `2 + 3 * 4` 可以构造成 `Add(Number(2), Mul(Number(3), Number(4)))`，乘法是加法的右子树。

Lowering 递归处理子表达式，再生成父表达式的指令。上述表达式会生成：

```text
%0 = const 2
%1 = const 3
%2 = const 4
%3 = mul %1, %2
%4 = add %0, %3
```

`IR` 按顺序存放 `Instruction`。每条指令含一个 `Op` 和可选的结果 `ValueId`。`mul` 的操作数为 `%1` 和 `%2`，结果为 `%3`。`print %4` 引用 `%4`，没有结果值，但会产生可观察的输出。IR 实现了 `Display`，可直接查看转换前后的指令。

Lowering 为每个计算结果分配新的 `ValueId`，用符号表记录变量名当前绑定的值。`let` 先处理右侧表达式，再更新绑定。对于 `let a = 1; let a = a + 2;`，第二条语句右侧读取旧绑定，计算结果获得新的 ID。引用尚未绑定的变量会返回错误。当前 IR 是直线执行的 SSA（静态单赋值）指令序列，定义和使用的先后关系可以通过一次顺序扫描检查。

## Verifier

| 规则 | 非法示例 |
| --- | --- |
| 操作数必须在当前指令之前定义 | `%1 = add %0, %99` 引用尚未定义的 `%99` |
| 每个 SSA 值只能定义一次 | 两条指令都以 `%0` 为结果 |
| `Const`、`Input`、`Add`、`Mul`、`Div` 必须有结果 | `div %0, %1` |
| `Print` 没有结果 | `%2 = print %0` |

所有计算值均为 `i64`。Verifier 检查 IR 的结构约束。优化前后的语义是否一致，需要另外通过执行对比或测试验证。

## 优化与解释执行

`PassManager::standard()` 注册以下四个 Pass。管理器在入口和每个 Pass 成功执行后调用 Verifier。`run` 打印每一步的 IR，命令行和宏通过 `run_with` 静默执行。

1. **常量折叠**从前往后遍历，用一张表记录已知常量。若两个操作数都是常量，就计算结果并替换为 `Const`，保留结果 ID。折叠和解释器都使用回绕算术。除法向零截断，`i64::MIN / -1` 回绕到 `i64::MIN`，除数为零时报错。
2. **代数化简**用已有值替换 `x + 0`、`0 + x`、`x * 1`、`1 * x` 和 `x / 1`，用已有的零替换 `x * 0` 和 `0 * x`。不能把 `x / x` 直接改成 1，因为输入可能为零。
3. **公共子表达式消除（CSE）**按操作及其操作数查找此前的结果。相同常量可以复用。加法、乘法按 SSA 编号排列查找键，所以 `x + y` 和 `y + x` 共用一次计算。输入、输出和可能失败的除法不参与合并。
4. **死代码消除**从后往前保留 `Input`、`Print`、未折叠的 `Div` 以及它们依赖的值。即使 `input() * 0` 化简为零，读取仍会发生，后续输入不会错位。

两个改写 Pass 共用一次顺序扫描的逻辑。每次先用替换表更新当前指令的操作数，再决定是否复用之前的值。如果复用，就记录从当前结果 ID 到保留 ID 的映射，并删除当前指令。这样可以连续处理 `(x + 0) * 1`，并同步更新引用结果的 `print`。

### 用运行时输入区分各个 Pass

运行 `cargo run -p compiler-frontend --example rewrite`。示例在优化结束后才给解释器传入数值，并通过 `execute_with_inputs` 比较优化前后的输出。

| [示例程序](../crates/compiler-frontend/examples/rewrite.mini)的阶段 | 指令数 | 变化 |
| --- | ---: | --- |
| 原始 IR | 11 | 两次 `input()` 的值分别是 `x` 和 `y` |
| 常量折叠 | 11 | 每条算术指令都有运行时操作数，IR 保持原样 |
| 代数化简 | 9 | `a = (x + 0) * 1` 的使用处直接引用 `x` |
| CSE | 8 | `b = x + y` 和 `c = y + x` 共用一次加法 |
| 死代码消除 | 6 | 删除无用的常量 0 和 1 |

最终 IR 保留两次读取和两次输出。对于输入 `3 4`，`%6` 是 7，`%8` 是 49。

```text
%0 = input
%1 = input
%6 = add %0, %1
%8 = mul %6, %6
print %8
print %6
```

## LLVM 后端

`compiler_llvm::compile_executable(&ir, output)` 接受优化前或优化后的 IR。后端先用核心库的 Verifier 检查 SSA 引用，再通过 Inkwell 创建本机目标机器，设置模块的目标三元组和数据布局，并构造返回值为 `i32` 的 `main` 函数。

| IR 操作 | LLVM 实现 |
| --- | --- |
| `Const` | 构造 `i64` 常量 |
| `Input` | 调用 `i64 @mini_input()` 从标准输入读取有符号整数 |
| `Add`、`Mul` | 生成不带 `nsw` 或 `nuw` 标记的整数运算，保持回绕语义 |
| `Div` | 已知除数时用 `sdiv`，对零报错，对 `-1` 用回绕取负。动态除数通过 `mini_div` 在运行时处理除零和溢出 |
| `Print` | 调用 `void @mini_print(i64)`，每个值输出一行 |

后端按 `ValueId` 保存 LLVM 值，允许死代码消除后编号不连续。含 `input()` 的程序可以在运行时进行算术运算。[集成测试](../crates/compiler-llvm/tests/native.rs)也直接编译未优化的 IR，将两种可执行文件的输出与解释器逐行比较。

`main` 返回 0。LLVM 验证模块后生成位置无关的目标代码。后端在输出目录下创建临时目录，写入程序和运行时的目标文件，调用 `cc` 链接，成功后才把可执行文件移到指定位置。

### print 的实现

参考 Rust 将格式化和写入分开的做法，`mini_print` 用栈上的 21 字节缓冲区容纳负号、最多 19 位十进制数字和换行符。它先用 `unsigned_abs()` 取得无符号大小，这样也能表示 `i64::MIN` 的绝对值。随后从换行符前一位开始，反复取余、除以 10，逆序填入数字，最后按需补负号。即使输入为 0，也会写入一个数字。

[构建脚本](../crates/compiler-llvm/build.rs)用 Rust 将这段 `no_std` 代码编译为 `runtime.o`，再由 `include_bytes!` 嵌入编译器。编译 `.mini` 文件时可以直接复用它。

在 Linux x86-64 上，链接参数 `-nostdlib -static` 让程序使用自己的 `_start` 入口。它调用生成的 `main`，并把返回值交给内核的 `exit`。输出函数 `write_all` 直接调用 `write`，处理短写和中断，其他写入错误会使程序以状态码 1 退出。其他平台保留系统启动代码，并通过 `putchar` 写出相同的字节。

## 内置示例

[pipeline.rs](../crates/compiler-core/examples/pipeline.rs) 手动注册常量折叠和死代码消除两个 Pass，演示以下纯常量程序。

```text
let a = 2 + 3;
let b = a * 4;
let unused = 100 + 200;
print(b);
```

`cargo run -p compiler-core --example pipeline` 的 IR 输出：

```text
=== Original IR ===
%0 = const 2
%1 = const 3
%2 = add %0, %1
%3 = const 4
%4 = mul %2, %3
%5 = const 100
%6 = const 200
%7 = add %5, %6
print %4

Running pass: constant-folding
%0 = const 2
%1 = const 3
%2 = const 5
%3 = const 4
%4 = const 20
%5 = const 100
%6 = const 200
%7 = const 300
print %4

Running pass: dead-code-elimination
%4 = const 20
print %4

=== Optimized IR ===
%4 = const 20
print %4

Result: [20]
```

常量折叠将三条算术指令改写为常量，指令数仍为 9。死代码消除只保留 `print %4` 及其直接依赖，最终剩 2 条。演示程序通过 `assert_eq!(before, after)` 检查两次执行的输出。
