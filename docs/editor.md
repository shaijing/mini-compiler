# 在 Zed 中编辑 Mini

[返回文档首页](README.md)

## 安装开发扩展

在仓库根目录运行以下命令。需要 Rust、rustup、Git 和 C 编译器。普通安装使用仓库中的 C 解析器，无需 LLVM 或 Node.js。

```sh
cargo install --locked --path crates/compiler-lsp
rustup target add wasm32-wasip2
./editors/zed/prepare.sh
```

在 Zed 的命令面板中执行 `zed: install dev extension`，选择仓库内的 `editors/zed` 目录。Zed 会构建扩展和语法，首次构建可能需要联网下载工具链。用 Zed 打开 [rewrite.mini](../crates/compiler-frontend/examples/rewrite.mini)，确认语言显示为 Mini。

扩展通过工作区的 `PATH` 查找 `mini-lsp`。如果只有高亮，在 Zed 终端中执行 `command -v mini-lsp`，确认 Cargo 的二进制目录（通常为 `~/.cargo/bin`）在路径中。调整环境后重新启动 Zed。

Zed 从 Git 获取语法。准备脚本把当前的 C 源文件和头文件复制到 `editors/zed/target/mini-grammar`，在这个独立的本地仓库中创建快照，并生成带有绝对 `file://` 地址和版本号的 `extension.toml`。主仓库无需提交或推送。移动项目或清理构建目录后要重新运行脚本。语法发生变化时先[重新生成解析器](README.md#单独测试前端)，再重新安装服务、运行准备脚本并重建开发扩展。

## 试用

将以下内容保存为 `demo.mini`。

```mini
let 值 = input();
let 值 = 值 + 1;
print(值);
```

- 悬停在第二行右侧的 `值` 上查看类型和声明行。跳转到定义应到第一行，最后一行的 `值` 则跳到第二行。
- 在第一行重命名变量，只会修改第一行和第二行右侧的名字。为避免误改，存在诊断或新名字已在文件内使用时会拒绝重命名。
- 把最后一行改成 `print(未知);`，查看未定义变量诊断。改回 `print(值);` 后诊断消失。
- 在表达式中触发补全，可见当前已声明的变量、关键字和内置函数。文件大纲列出各条 `let` 声明。

## 接入其他编辑器

将 `.mini` 关联到语言 ID `mini`，用 `mini-lsp` 启动标准输入输出服务，无需参数。服务器按文档独立分析，支持 UTF-16 位置、增量和全文同步、发布诊断、补全、悬停、定义、引用和重命名。诊断来自文本前端，不执行程序或调用 LLVM。Mini 暂无跨文件导入。

## 验证

```sh
cargo test --locked -p compiler-lsp
cargo build --locked --manifest-path editors/zed/Cargo.toml --target wasm32-wasip2 --release
```

协议测试启动真实的 `mini-lsp` 子进程，覆盖从初始化、文档编辑到关闭服务的完整通信过程。
