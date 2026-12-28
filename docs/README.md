# Mini Compiler

这是一个用 Rust 2024 实现的教学编译器，支持整数表达式、变量绑定和输出语句。可以用 `mini-compiler` 把源码编译成本机可执行文件，也可以用 `compute!` 在 Rust 编译期求值，或直接构造 AST 交给解释器执行。

- [架构与实现](architecture.md)介绍 Tree-sitter 前端、AST、线性 SSA IR、优化、解释器和 LLVM 后端。
- [Zed 扩展与语言服务器](editor.md)介绍本地安装、试用和协议测试。
- [DSL 用法与后续路线](roadmap.md)给出 `compute!` 示例，以及图分析、类型系统、控制流和工作流执行的扩展方向。

## 生成可执行文件

构建 `compiler-llvm` 需要 LLVM 23.1 开发库和 `llvm-config`，链接程序需要系统 C 编译器驱动 `cc`。如果安装了多个 LLVM 版本，可设置 `LLVM_SYS_231_PREFIX` 指向包含 `bin/llvm-config` 的安装目录。用 `CC=clang` 可以改用 Clang 链接。

在仓库根目录编译并运行[示例源码](../crates/compiler-llvm/examples/compute.mini)：

```sh
cargo run -p compiler-llvm -- crates/compiler-llvm/examples/compute.mini -o target/compute
./target/compute
```

程序按顺序打印两行：

```text
20
42
```

源码直接写 `let` 和 `print` 语句。省略 `-o` 时输出到当前目录的 `a.out`。要重复编译自己的程序，可先执行 `cargo build --release -p compiler-llvm`，再使用 `./target/release/mini-compiler input.mini -o program`。

表达式支持 `+`、`*`、`/` 和括号。乘除法优先于加法，同级运算从左到右计算。整数除法向零截断，例如 `print(-7 / 2);` 输出 `-3`。编译时已知除数为零会报错，运行时除零则以状态码 1 退出。

在 Linux x86-64 上，生成的程序自带用 Rust 编写的[运行时](../crates/compiler-llvm/runtime/lib.rs)，直接通过 Linux 系统调用读写和退出。`cc` 只负责链接，运行程序无需 libc、Rust 标准库或 LLVM。其他平台仍使用系统启动代码和 C 运行库。

## 观察代数化简和公共子表达式消除

[示例源码](../crates/compiler-frontend/examples/rewrite.mini)用两次 `input()` 读取 `x` 和 `y`，因此编译时无法预先算出 `x + y`。第一条命令需要 Rust 和 C 编译器，能看到每个 Pass 之后的 IR。后两条命令编译并运行同一份源码。

```sh
cargo run -p compiler-frontend --example rewrite
cargo run -p compiler-llvm -- crates/compiler-frontend/examples/rewrite.mini -o target/rewrite
printf '3 4\n' | ./target/rewrite
```

程序输出两行 `49` 和 `7`。换一组输入可以直接再次运行 `target/rewrite`。每次 `input()` 从标准输入读取一个十进制 `i64`，多个数用空白分隔。缺少输入、格式错误或超出范围时，程序以状态码 1 退出。`compute!` 在编译期求值，只支持不含 `input()` 的程序。

## 单独测试前端

`compiler_frontend::parse(source)` 将源码解析为 `compiler_core::ast::Program`。解析失败时返回 `Vec<Diagnostic>`，每条诊断都包含类别、源码字节范围和消息。仓库包含生成好的 C 解析器，安装 Rust 和 C 编译器即可测试前端，无需 LLVM 或 Node.js。

```sh
cargo test -p tree-sitter-mini -p compiler-frontend
```

修改 [grammar.js](../tree-sitter-mini/grammar.js) 后，在安装了 Node.js 和 Tree-sitter CLI 的环境下重新生成解析器并运行语法测试。本仓库使用 CLI 0.26.11 验证。

```sh
cd tree-sitter-mini
tree-sitter generate
tree-sitter test
cargo test -p tree-sitter-mini -p compiler-frontend
```

语法变更应同时更新 `src/` 下的生成文件、对应的语法测试和受影响的高亮查询。

## 运行解释器和过程宏

这两个示例无需 LLVM。在仓库根目录执行：

```sh
cargo run -p compiler-core --example pipeline
cargo run -p compiler-macro --example compute
```

核心示例会打印原始 IR、每个 Pass 之后的 IR 和最终结果。内置示例的指令数从 9 条降为 2 条，优化前后解释执行都返回 `[20]`。

宏示例会打印 `[20, 42]`。
