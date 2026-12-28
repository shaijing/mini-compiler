# Mini Compiler

这是一个用 Rust 2024 实现的教学编译器，支持整数表达式、变量绑定和输出语句。可以用 `mini-compiler` 把源码编译成本机可执行文件，也可以用 `compute!` 在 Rust 编译期求值，或直接构造 AST 交给解释器执行。

- [架构与实现](architecture.md)介绍手写前端、AST、线性 SSA IR、优化、解释器和 LLVM 后端。
- [DSL 用法与后续路线](roadmap.md)给出 `compute!` 示例，以及规则改写、图分析、类型系统、控制流和工作流执行的扩展方向。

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

表达式支持 `+`、`*`、`/` 和括号。乘除法优先于加法，同级运算从左到右计算。整数除法向零截断，例如 `print(-7 / 2);` 输出 `-3`。除数为零会导致编译失败。

在 Linux x86-64 上，生成的程序自带用 Rust 编写的 [`mini_print`](../crates/compiler-llvm/runtime/lib.rs)，直接通过 Linux 系统调用输出和退出。`cc` 只负责链接，运行程序无需 libc、Rust 标准库或 LLVM。其他平台仍使用系统启动代码和 C 运行库的 `putchar` 输出字节。

## 单独测试前端

`compiler_frontend::parse(source)` 将源码解析为 `compiler_core::ast::Program`。手写前端只依赖 `compiler-core`，可以在没有 LLVM 的环境中运行以下测试。

```sh
cargo test -p compiler-frontend
```

## 运行解释器和过程宏

这两个示例无需 LLVM。在仓库根目录执行：

```sh
cargo run -p compiler-core --example pipeline
cargo run -p compiler-macro --example compute
```

核心示例会打印原始 IR、每个 Pass 之后的 IR 和最终结果。内置示例的指令数从 9 条降为 2 条，优化前后解释执行都返回 `[20]`。

宏示例会打印 `[20, 42]`。
