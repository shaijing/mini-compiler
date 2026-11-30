# 后续路线

[返回文档首页](README.md)

当前实现已覆盖手工 AST、线性 SSA、Lowering、Verifier、PassManager、常量折叠、死代码消除和解释执行。下面的阶段编号表示建议的开发顺序。

| 阶段 | 方向 | 可验证的结果 |
| --- | --- | --- |
| V0.3 | 规则改写 | 支持 `x + 0 → x`、`x * 1 → x` 等代数化简，以及对纯操作的公共子表达式消除（CSE）。用具有非编译期已知输入的示例单独验证规则，区分规则改写与常量折叠。 |
| V0.4 | 图分析 | 建立使用到定义（Use-Def）及定义到使用（Def-Use）的索引。替换操作数后，索引和 IR 保持一致。对于无环数据依赖，能按拓扑顺序遍历。 |
| V0.5 | 类型系统 | 先加入 `Bool` 和比较操作，再按需要扩展 `Float`、`String`、`Dataset` 或 `Tensor`。为操作定义输入输出约束，验证合法转换并拒绝类型不匹配。 |
| V0.6 | 控制流 | 引入 BasicBlock、CFG 和分支，使用 Phi 节点或块参数合并路径上的值。扩展 Verifier 检查块终结指令、支配关系和合流参数，并用条件分支与循环验证解释执行。 |
| V0.7 | DSL 和过程宏 | 将 DSL 的 token 解析成现有 AST，复用 lowering 和优化流程。用 `syn` 解析、用 `quote` 生成 Rust 代码，给语法和变量错误保留源码位置。 |
| V0.8 | 多层工作流 IR | 将逻辑计划转换为物理计划，再由运行时执行。用一个读取、过滤、映射、写出的例子验证数据依赖及副作用顺序。 |

扩展时可以先为现有流程补齐回归测试，覆盖未定义变量、非法 SSA、同名变量遮蔽、整数溢出和多条 `Print` 的顺序。对优化 Pass，分别检查生成的 IR 以及优化前后的执行结果。

## 接入 Rust 过程宏

计划中的 DSL 可以沿用现有计算示例：

```rust,ignore
let result = compute! {
    let a = 2 + 3;
    let b = a * 4;
    print(b);
};
```

接入时可将项目拆成 Cargo workspace。将 AST、IR、校验与优化放入 `compiler-core`，由 `compiler-macro` 负责 token 解析、诊断和 Rust 代码生成。如果生成的代码需要执行计划，再用 `compiler-runtime` 提供运行时接口。编译器核心可以继续用普通 Rust 程序调用和测试。

## 扩展到工作流

工作流可以复用 `ValueId` 表达任务之间的数据依赖。逻辑层可以增加 `Read`、`Filter`、`Map`、`Join` 和 `Write` 等操作，物理层再为读取、过滤和映射选择具体执行方式。

```text
逻辑计划   Read → Filter(age > 18) → Map(normalize) → Write
优化计划   FilteredRead(age > 18) → Map(normalize) → Write
物理计划   CsvScan → PredicateKernel → ParallelMap(workers=4) → FileSink
```

逻辑优化可以从谓词下推和算子融合开始。物理计划负责表达并行度等执行策略，运行时根据依赖关系调度任务并处理失败。引入文件或数据库操作后，副作用模型需要表达读写和顺序约束。判断能否删除或重排指令时，还要考虑错误是否可观察、输出顺序是否必须保留，以及重试是否会重复写入。

## 延伸阅读

- 词法分析、解析和解释执行。[Crafting Interpreters](https://craftinginterpreters.com/)
- 简单 IR、SSA 和数据流分析。[Bril](https://capra.cs.cornell.edu/bril/)
- 模式改写和多层 lowering。[MLIR Toy Tutorial](https://mlir.llvm.org/docs/Tutorials/Toy/)
- 逻辑计划、物理计划和查询优化。[Apache DataFusion](https://datafusion.apache.org/)
- Rust 编译器的 AST、HIR 和 MIR。[Rust Compiler Development Guide](https://rustc-dev-guide.rust-lang.org/)
- Rust 编译器后端和代码生成。[Cranelift](https://github.com/bytecodealliance/wasmtime/tree/main/cranelift)
- E-Graph 和等式饱和。[egg](https://github.com/egraphs-good/egg)
