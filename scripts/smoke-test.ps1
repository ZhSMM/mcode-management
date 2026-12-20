<#
    端到端冒烟测试（不需要浏览器）

    在架构中的位置：
      这是「验收脚本」，用于在后端启动后快速验证核心链路是否正常。
      它模拟了前端会做的事：登录 -> 拿 Token -> 调动态菜单 -> 用户 CRUD -> 校验 401/403。

    初学者先看这里：
      1. 先启动后端： cd backend; cargo run
      2. 再执行：       .\scripts\smoke-test.ps1
      3. 每一项会打印 [通过] 或 [失败]，最后给出汇总。

    用到的 API / 关键依赖：
      - Invoke-RestMethod：PowerShell 内置的 HTTP 客户端（不需要装任何东西）。
      - 这里所有请求都直连 http://127.0.0.1:3000/api，不经过前端代理。
#>

param(
    # 后端地址，默认与项目约定一致
    [string]$BaseUrl = 'http://127.0.0.1:3000/api'
)

$ErrorActionPreference = 'Stop'
$script:passed = 0
$script:failed = 0

function Write-Result {
    param([bool]$Ok, [string]$Title, [string]$Detail = '')
    if ($Ok) {
        $script:passed++
        Write-Host ("  [通过] {0}{1}" -f $Title, $(if ($Detail) { "  ->  $Detail" } else { '' })) -ForegroundColor Green
    } else {
        $script:failed++
        Write-Host ("  [失败] {0}{1}" -f $Title, $(if ($Detail) { "  ->  $Detail" } else { '' })) -ForegroundColor Red
    }
}

function Invoke-Api {
    param(
        [string]$Method = 'GET',
        [string]$Path,
        [object]$Body = $null,
        [string]$Token = $null
    )
    $headers = @{}
    if ($Token) { $headers['Authorization'] = "Bearer $Token" }
    $params = @{
        Method  = $Method
        Uri     = "$BaseUrl$Path"
        Headers = $headers
    }
    if ($null -ne $Body) {
        $params['ContentType'] = 'application/json'
        $params['Body'] = ($Body | ConvertTo-Json -Depth 10 -Compress)
    }
    try {
        $resp = Invoke-RestMethod @params
        return @{ Ok = $true; Status = 200; Data = $resp }
    } catch {
        $status = 0
        if ($_.Exception.Response) { $status = [int]$_.Exception.Response.StatusCode }
        $payload = $null
        try { $payload = $_.ErrorDetails.Message | ConvertFrom-Json } catch { }
        return @{ Ok = $false; Status = $status; Data = $payload; Error = $_.Exception.Message }
    }
}

Write-Host ''
Write-Host '==================== 后端冒烟测试 ====================' -ForegroundColor Cyan
Write-Host "目标地址：$BaseUrl" -ForegroundColor DarkGray

# ---------- 1. 健康检查 ----------
Write-Host "`n[1] 健康检查" -ForegroundColor Yellow
$health = Invoke-Api -Path '/health'
$dsOk = $false
if ($health.Ok -and $health.Data.data.status -eq 'ok') {
    $names = @($health.Data.data.datasources | ForEach-Object { $_.name })
    $dsOk = ($names -contains 'primary') -and ($names -contains 'analytics')
    Write-Result $dsOk '健康检查返回 ok' ("数据源：" + ($names -join ', '))
} else {
    Write-Result $false '健康检查返回 ok' ("状态码 {0}" -f $health.Status)
}

# ---------- 2. 未登录访问受保护接口 ----------
Write-Host "`n[2] 未登录应返回 401" -ForegroundColor Yellow
$noAuth = Invoke-Api -Path '/users'
Write-Result (-not $noAuth.Ok -and $noAuth.Status -eq 401) '无 Token 访问 /users 返回 401' ("实际状态码 {0}" -f $noAuth.Status)

# ---------- 3. 登录 ----------
Write-Host "`n[3] 登录" -ForegroundColor Yellow
$login = Invoke-Api -Method 'POST' -Path '/auth/login' -Body @{ username = 'admin'; password = 'admin123456' }
if ($login.Ok -and $login.Data.data.token) {
    $token = $login.Data.data.token
    Write-Result $true 'admin 登录成功' ("角色：" + ($login.Data.data.roles -join ','))
    Write-Result (@($login.Data.data.permissions) -contains '*') 'admin 拥有 * 通配权限'
} else {
    Write-Result $false 'admin 登录成功' ("状态码 {0}" -f $login.Status)
    Write-Host "`n后端未就绪或账号不正确，终止测试。" -ForegroundColor Red
    exit 1
}

# ---------- 4. 动态菜单 ----------
Write-Host "`n[4] 动态菜单（后端下发，前端据此渲染侧边栏）" -ForegroundColor Yellow
$routes = Invoke-Api -Path '/menus/routes' -Token $token
$routeOk = $false
$routeDetail = ''
if ($routes.Ok) {
    $tree = @($routes.Data.data)
    $hasSystem = $false
    foreach ($node in $tree) {
        if ($node.path -eq '/system') { $hasSystem = $true }
    }
    $routeOk = ($tree.Count -ge 3) -and $hasSystem
    $routeDetail = ("顶级节点 {0} 个：{1}" -f $tree.Count, (($tree | ForEach-Object { $_.meta.title }) -join ' / '))
} else {
    $routeDetail = ("状态码 {0}" -f $routes.Status)
}
Write-Result $routeOk '路由树结构正确（含「系统管理」目录）' $routeDetail

# ---------- 5. 用户 CRUD ----------
Write-Host "`n[5] 用户增删改查" -ForegroundColor Yellow
$stamp  = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$newName = "smoke_$stamp"

$created = Invoke-Api -Method 'POST' -Path '/users' -Token $token -Body @{
    username = $newName; password = 'Smoke@123456'; nickname = '冒烟测试用户'
    email = 'smoke@example.com'; phone = '13000000000'; deptId = 2; status = 1
    remark = '由 smoke-test.ps1 创建'; roleIds = @(2)
}
$createdId = 0
if ($created.Ok -and $created.Data.data.id) {
    $createdId = [int]$created.Data.data.id
    Write-Result $true "创建用户 $newName" ("id=$createdId")
} else {
    Write-Result $false "创建用户 $newName" ("状态码 {0} {1}" -f $created.Status, $created.Data.message)
}

if ($createdId -gt 0) {
    $updated = Invoke-Api -Method 'PUT' -Path "/users/$createdId" -Token $token -Body @{ nickname = '冒烟测试用户(已改)' }
    Write-Result $updated.Ok '修改用户昵称'

    $listed = Invoke-Api -Path "/users?page=1&pageSize=10&keyword=$newName" -Token $token
    $found = $false
    if ($listed.Ok) { $found = (@($listed.Data.data.list).Count -ge 1) }
    Write-Result $found '按关键字查询到刚创建的用户'

    $deleted = Invoke-Api -Method 'DELETE' -Path "/users/$createdId" -Token $token
    Write-Result $deleted.Ok '删除用户'
}

# ---------- 6. 权限不足应返回 403 ----------
Write-Host "`n[6] 低权限账号越权应返回 403" -ForegroundColor Yellow
$weak = Invoke-Api -Method 'POST' -Path '/auth/login' -Body @{ username = 'zhangsan'; password = 'zhangsan123456' }
if ($weak.Ok -and $weak.Data.data.token) {
    $weakToken = $weak.Data.data.token
    Write-Result (@($weak.Data.data.permissions) -notcontains '*') 'zhangsan 不是 * 通配权限' ("权限：" + ($weak.Data.data.permissions -join ','))

    # zhangsan 只有 system:user:list / system:user:create，没有 system:user:delete
    $forbidden = Invoke-Api -Method 'DELETE' -Path '/users/999999' -Token $weakToken
    Write-Result (-not $forbidden.Ok -and $forbidden.Status -eq 403) '无删除权限时返回 403' ("实际状态码 {0}" -f $forbidden.Status)

    # 低权限用户看到的菜单应该比 admin 少
    $weakRoutes = Invoke-Api -Path '/menus/routes' -Token $weakToken
    if ($weakRoutes.Ok) {
        $weakCount = @($weakRoutes.Data.data).Count
        $adminCount = @($routes.Data.data).Count
        Write-Result ($weakCount -lt $adminCount) '低权限账号菜单更少' ("zhangsan 顶级菜单 {0} 个 < admin {1} 个" -f $weakCount, $adminCount)
    }
} else {
    Write-Result $false 'zhangsan 登录成功' ("状态码 {0}" -f $weak.Status)
}

# ---------- 7. 停用账号不能登录 ----------
Write-Host "`n[7] 停用账号不能登录" -ForegroundColor Yellow
$disabled = Invoke-Api -Method 'POST' -Path '/auth/login' -Body @{ username = 'lisi'; password = 'lisi123456' }
Write-Result (-not $disabled.Ok) '停用账号登录被拒绝' ("状态码 {0}" -f $disabled.Status)

# ---------- 汇总 ----------
Write-Host ''
Write-Host '====================================================' -ForegroundColor Cyan
Write-Host ("  通过 {0} 项，失败 {1} 项" -f $script:passed, $script:failed) -ForegroundColor $(if ($script:failed -eq 0) { 'Green' } else { 'Red' })
Write-Host '====================================================' -ForegroundColor Cyan

if ($script:failed -gt 0) { exit 1 }
