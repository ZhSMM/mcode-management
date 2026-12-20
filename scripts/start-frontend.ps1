<#
    启动 Vue3 前端（开发模式）

    在架构中的位置：
      这是「一键启动」脚本的第 2 步，负责把 Vue 前端开发服务器跑起来。
      前端监听 http://127.0.0.1:5173，并通过 Vite 代理把 /api 转发给 Rust 后端。

    初学者先看这里：
      1. PowerShell 里进入项目根目录；
      2. 执行： .\scripts\start-frontend.ps1
      3. 浏览器打开 http://127.0.0.1:5173
      4. 默认账号：admin / admin123456

    用到的 API / 关键依赖：
      - npm install：安装前端依赖（package.json 里声明的 Vue、Element Plus 等）。
      - npm run dev：启动 Vite 开发服务器，带热更新（改代码浏览器自动刷新）。

    常见问题：
      - 端口 5173 被占用：改 frontend/vite.config.ts 里 server.port。
      - 依赖装不上：确认网络可访问 npm registry；公司网络可用 npm config set registry <镜像地址>。
#>

$ErrorActionPreference = 'Stop'

$projectRoot = Split-Path -Parent $PSScriptRoot
$frontendDir = Join-Path $projectRoot 'frontend'

if (-not (Test-Path $frontendDir)) {
    throw "找不到前端目录：$frontendDir"
}

Set-Location $frontendDir

# ---- 第一次运行时安装依赖 ----
if (-not (Test-Path 'node_modules')) {
    Write-Host '==> 首次运行，正在安装前端依赖（npm install）...' -ForegroundColor Cyan
    npm install --no-audit --no-fund
    if ($LASTEXITCODE -ne 0) {
        throw "npm install 失败，退出码：$LASTEXITCODE"
    }
}

Write-Host '==> 启动 Vue 前端（npm run dev）...' -ForegroundColor Cyan
Write-Host '    访问地址：http://127.0.0.1:5173' -ForegroundColor DarkGray
Write-Host '    代理规则：/api  ->  http://127.0.0.1:3000/api' -ForegroundColor DarkGray

npm run dev
