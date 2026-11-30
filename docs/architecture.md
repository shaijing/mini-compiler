# 架构与实现

[返回文档首页](README.md)

## 编译流程

完整的文本前端通常把源码切成 token，再解析成 AST。本项目支持手工构造 AST，也可以通过 `compute!` 在 Rust 编译期把 DSL 转成 AST。两条入口复用同一套编译器核心。

```text
手工构造 AST → Lowering → 原始 IR → Verifier → 解释执行（记录基线）
                              │
                              └→ PassManager
                                   → 常量折叠 → 校验
                                   → 死代码消除 → 校验
                                   → 优化后 IR → 解释执行 → 对比输出
```

| 文件 | 职责 |
| --- | --- |
| [compiler-macro](../crates/compiler-macro/src/lib.rs) | 解析 DSL、复用核心编译流程并生成输出向量 |
| [pipeline.rs](../crates/compiler-core/examples/pipeline.rs) | 构造示例 AST、运行整个流程并比较输出 |
| [src/ast.rs](../crates/compiler-core/src/ast.rs) | 定义表达式、语句和程序 |
| [src/ir.rs](../crates/compiler-core/src/ir.rs) | 定义 SSA 值、操作、指令和文本输出 |
| [src/lowering.rs](../crates/compiler-core/src/lowering.rs) | 解析变量绑定并从 AST 生成 IR |
| [src/verifier.rs](../crates/compiler-core/src/verifier.rs) | 检查指令和 SSA 引用是否合法 |
| [src/passes/mod.rs](../crates/compiler-core/src/passes/mod.rs) | 定义 Pass 接口，编排执行和校验 |
| [src/passes/constant_folding.rs](../crates/compiler-core/src/passes/constant_folding.rs) | 预计算常量运算 |
| [src/passes/dce.rs](../crates/compiler-core/src/passes/dce.rs) | 删除对输出无贡献的指令 |
| [src/interpreter.rs](../crates/compiler-core/src/interpreter.rs) | 按顺序执行 IR 并收集输出 |

## AST → IR

`Program` 包含一组 `Stmt`，语句支持 `Let` 和 `Print`。表达式 `Expr` 支持 `Number`、`Var`、`Add` 和 `Mul`。二元表达式用 `Box<Expr>` 表达递归结构。例如 `2 + 3 * 4` 可以构造成 `Add(Number(2), Mul(Number(3), Number(4)))`，乘法是加法的右子树。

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
| `Const`、`Add`、`Mul` 必须有结果 | `add %0, %1` |
| `Print` 没有结果 | `%2 = print %0` |

所有计算值均为 `i64`。Verifier 检查 IR 的结构约束。优化前后的语义是否一致，需要另外通过执行对比或测试验证。

## 优化与解释执行

PassManager 按注册顺序执行 Pass，在流水线入口和每个 Pass 成功执行后调用 Verifier，并打印每一步生成的 IR。

1. **常量折叠**从前往后遍历，用一张表记录已知常量。如果加法或乘法的两个操作数都是常量，就将原操作替换为 `Const`，保留结果 ID，使下游指令可以继续引用它。折叠和解释器均使用 `wrapping_add` 和 `wrapping_mul`，让整数溢出的行为保持一致。
2. **死代码消除**从后往前遍历，以有副作用的 `Print` 为起点追踪依赖。保留一条指令时，把它引用的值标为活跃。遍历结束后恢复保留指令的原始顺序。没有活跃结果的纯计算可以删除。
3. **解释执行**先校验 IR，再按指令顺序维护 `ValueId → i64` 的映射。`Print` 将值追加到 `Vec<i64>`，调用方可以直接比较优化前后的输出及其顺序。

## 内置示例

以下语法用于展示 [pipeline.rs](../crates/compiler-core/examples/pipeline.rs) 中手工构造的程序。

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
