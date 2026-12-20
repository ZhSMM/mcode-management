# scripts 说明

这里放的是**面向初学者的一键启动脚本**，目的是让你不用记住一长串命令。

| 脚本 | 作用 | 前提 |
| --- | --- | --- |
| `start-backend.ps1` | 启动 Rust 后端（`cargo run`），监听 `127.0.0.1:3000` | 已安装 Rust（`cargo --version` 有输出） |
| `start-frontend.ps1` | 启动 Vue 前端（`npm run dev`），监听 `127.0.0.1:5173` | 已安装 Node.js（`node --version` 有输出） |

## 使用方法

打开 PowerShell，**进入项目根目录**（也就是本文件的上两级），然后：

```powershell
# 终端 1：启动后端
.\scripts\start-backend.ps1

# 终端 2：启动前端
.\scripts\start-frontend.ps1
```

两个终端都要保持打开。关掉哪个，对应服务就停了。

## 如果 PowerShell 拒绝执行脚本

Windows 默认的执行策略会拦截 `.ps1`。**只在当前这个 PowerShell 窗口**放行即可（不会永久修改系统设置）：

```powershell
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
```

## 不想用脚本的话

```powershell
# 后端
cd backend
cargo run

# 前端
cd frontend
npm install
npm run dev
```
