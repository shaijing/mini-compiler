# Mini Compiler

这是一个用 Rust 实现的教学编译器，处理整数表达式、变量绑定和输出语句。项目使用 Rust 2024 edition。演示程序在 Rust 代码中直接构造 AST，经过 lowering、IR 校验和优化后，由解释器执行。`compute!` 过程宏提供编译期 DSL 入口。

- [架构与实现](architecture.md)说明 AST、线性 SSA IR、Verifier、PassManager 和解释器如何协作，并给出各阶段的实际输出。
- [DSL 用法与后续路线](roadmap.md)给出 `compute!` 示例，以及规则改写、图分析、类型系统、控制流和工作流执行的扩展方向。

## 运行

在仓库根目录执行：

```sh
cargo run -p compiler-core --example pipeline
cargo run -p compiler-macro --example compute
```

核心示例会打印原始 IR、每个 Pass 之后的 IR 和最终结果。内置示例的指令数从 9 条降为 2 条，优化前后解释执行都返回 `[20]`。

宏示例会打印 `[20, 42]`。
