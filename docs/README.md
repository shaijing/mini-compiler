# Mini Compiler

这是一个用 Rust 标准库实现的教学编译器，处理整数表达式、变量绑定和输出语句。项目使用 Rust 2024 edition。演示程序在 Rust 代码中直接构造 AST，经过 lowering、IR 校验和优化后，由解释器执行。文本解析、控制流和机器码生成在当前范围之外。

- [架构与实现](architecture.md)说明 AST、线性 SSA IR、Verifier、PassManager 和解释器如何协作，并给出各阶段的实际输出。
- [后续路线](roadmap.md)说明如何扩展到规则改写、图分析、类型系统、控制流、过程宏和工作流执行。

## 运行

在仓库根目录执行：

```sh
cargo run
```

程序会打印原始 IR、每个 Pass 之后的 IR 和最终结果。内置示例的指令数从 9 条降为 2 条，优化前后解释执行都返回 `[20]`。
