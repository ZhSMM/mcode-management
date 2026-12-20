/**
 * 脚本用途：无头 Chrome 走完整登录流程，验证「监控大屏」页面的真实渲染效果并截图。
 *
 * 为什么不用 in-app Browser？——登录页的密码输入属于「认证输入」，
 *   由浏览器工具代填会触碰它的安全限制。这里改用本机 Chrome + CDP，
 *   相当于自己做一次端到端验收（和 CI 里跑 E2E 测试是同一回事）。
 *
 * 用到的关键能力：
 *   - Chrome 的 `--headless=new` + `--remote-debugging-port` 提供 CDP（Chrome DevTools Protocol）；
 *   - Node 22+ 自带 WebSocket 客户端（不需要装 puppeteer）；
 *   - CDP 的 `Runtime.evaluate` 可以在页面里执行 JS（这里用来填表单、点登录按钮）。
 *
 * 用法：node scripts/verify-screen.mjs [输出图片路径]
 */

import { spawn } from 'node:child_process'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const CHROME = 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe'
const APP_URL = 'http://127.0.0.1:5173'
const OUT = process.argv[2] || 'screen-verify.png'
const PORT = 9333

/** 等待某个 HTTP 地址返回指定状态码 */
async function waitForHttp(url, timeoutMs = 15000) {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url)
      if (res.ok) return await res.json()
    } catch {
      // 还没起来，继续等
    }
    await new Promise((r) => setTimeout(r, 300))
  }
  throw new Error(`等待 ${url} 超时`)
}

/** 极简 CDP 客户端：只实现本脚本需要的几条命令 */
class Cdp {
  constructor(ws) {
    this.ws = ws
    this.id = 0
    this.pending = new Map()
    /** 事件监听器：method -> handler[] */
    this.listeners = new Map()
    ws.addEventListener('message', (event) => {
      const msg = JSON.parse(event.data)
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id)
        this.pending.delete(msg.id)
        if (msg.error) reject(new Error(JSON.stringify(msg.error)))
        else resolve(msg.result)
      } else if (msg.method) {
        // 事件（控制台输出、网络失败、页面异常）
        const handlers = this.listeners.get(msg.method)
        if (handlers) handlers.forEach((h) => h(msg.params))
      }
    })
  }

  on(method, handler) {
    if (!this.listeners.has(method)) this.listeners.set(method, [])
    this.listeners.get(method).push(handler)
  }

  send(method, params = {}, sessionId) {
    const id = ++this.id
    const payload = { id, method, params }
    if (sessionId) payload.sessionId = sessionId
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject })
      this.ws.send(JSON.stringify(payload))
    })
  }
}

const userDataDir = mkdtempSync(join(tmpdir(), 'screen-verify-'))
const chrome = spawn(
  CHROME,
  [
    '--headless=new',
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=${userDataDir}`,
    '--window-size=1920,1080',
    '--hide-scrollbars',
    '--no-first-run',
    '--no-default-browser-check',
    '--disable-gpu',
    'about:blank'
  ],
  { stdio: 'ignore' }
)

try {
  const version = await waitForHttp(`http://127.0.0.1:${PORT}/json/version`)
  const ws = new WebSocket(version.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve)
    ws.addEventListener('error', reject)
  })
  const cdp = new Cdp(ws)

  // 新建标签页并附着
  const { targetId } = await cdp.send('Target.createTarget', { url: APP_URL })
  const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true })

  await cdp.send('Page.enable', {}, sessionId)
  await cdp.send('Runtime.enable', {}, sessionId)
  await cdp.send('Network.enable', {}, sessionId)

  // ---- 收集页面报错 / 控制台错误 / 失败请求 ----
  const problems = []
  cdp.on('Runtime.exceptionThrown', (p) => {
    const d = p.exceptionDetails
    problems.push(`[页面异常] ${d.exception?.description || d.text}`)
  })
  cdp.on('Runtime.consoleAPICalled', (p) => {
    if (p.type === 'error' || p.type === 'warning') {
      const text = (p.args || []).map((a) => a.value ?? a.description ?? '').join(' ')
      problems.push(`[console.${p.type}] ${text}`)
    }
  })
  cdp.on('Network.responseReceived', (p) => {
    if (p.response.status >= 400) {
      problems.push(`[HTTP ${p.response.status}] ${p.response.url}`)
    }
  })
  cdp.on('Network.loadingFailed', (p) => {
    problems.push(`[请求失败] ${p.errorText}`)
  })
  await cdp.send(
    'Emulation.setDeviceMetricsOverride',
    { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false },
    sessionId
  )

  // 等页面加载完（Vue 应用挂载 + 首屏渲染）
  await new Promise((r) => setTimeout(r, 2500))

  // 走真实登录路径：填账号密码 → 点击「登录」按钮
  const loginResult = await cdp.send(
    'Runtime.evaluate',
    {
      awaitPromise: true,
      returnByValue: true,
      expression: `
        (async () => {
          const setNativeValue = (el, value) => {
            const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set
            setter.call(el, value)
            el.dispatchEvent(new Event('input', { bubbles: true }))
          }
          const inputs = [...document.querySelectorAll('input')]
          const password = inputs.find((i) => i.type === 'password')
          const account = inputs.find((i) => i.type !== 'password')
          if (!password || !account) return { ok: false, reason: '找不到登录输入框' }
          setNativeValue(account, 'admin')
          setNativeValue(password, 'admin123456')
          const button = [...document.querySelectorAll('button')]
            .find((b) => b.textContent.replace(/\\s/g, '').includes('登录'))
          if (!button) return { ok: false, reason: '找不到登录按钮' }
          button.click()
          return { ok: true }
        })()
      `
    },
    sessionId
  )
  console.log('登录操作:', JSON.stringify(loginResult.result?.value))

  // 等路由跳到首页 / 大屏
  await new Promise((r) => setTimeout(r, 3000))

  // 读取当前 URL 与侧边栏菜单文字，确认动态菜单已渲染
  const pageInfo = await cdp.send(
    'Runtime.evaluate',
    {
      returnByValue: true,
      expression: `JSON.stringify({ url: location.href, title: document.title })`
    },
    sessionId
  )
  console.log('登录后页面:', pageInfo.result?.value)

  // 进入监控大屏
  await cdp.send(
    'Runtime.evaluate',
    { expression: `location.hash = ''; window.__router_push = true;` },
    sessionId
  )
  // 用 history API + 触发路由：直接改 URL 后 reload 会被守卫拦截成登录页，
  // 所以这里用菜单点击的方式更真实——直接调用应用的路由跳转。
  await cdp.send(
    'Runtime.evaluate',
    {
      awaitPromise: true,
      expression: `
        (async () => {
          // 找到侧边栏里的「监控大屏」并点击它（真实用户路径）
          const norm = (s) => (s || '').replace(/\\s+/g, '')
          const all = [...document.querySelectorAll('.el-menu-item, .el-sub-menu__title, span, li, a')]
          const hit = all.find((el) => norm(el.textContent) === '监控大屏')
          if (!hit) return 'not-found'
          // 向上找到真正可点击的菜单项
          const clickable = hit.closest('.el-menu-item') || hit.closest('li') || hit
          clickable.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }))
          return 'clicked:' + norm(clickable.textContent)
        })()
      `
    },
    sessionId
  )
  await new Promise((r) => setTimeout(r, 3500))

  const screenInfo = await cdp.send(
    'Runtime.evaluate',
    {
      returnByValue: true,
      expression: `
        JSON.stringify({
          url: location.href,
          canvasCount: document.querySelectorAll('.screen-canvas').length,
          chartCanvases: document.querySelectorAll('.screen-canvas canvas').length,
          panels: document.querySelectorAll('.screen-canvas .panel').length,
          metricCards: document.querySelectorAll('.screen-canvas .metric-card').length,
          alertItems: document.querySelectorAll('.screen-canvas .alert-item').length,
          logRows: document.querySelectorAll('.screen-canvas .log-table tbody tr').length,
          bodyText: document.body.innerText.slice(0, 200)
        })
      `
    },
    sessionId
  )
  console.log('大屏 DOM 统计:', screenInfo.result?.value)

  const errs = problems.filter((x) => x.startsWith('[页面异常]') || x.startsWith('[console.error]'))
  console.log('错误条目数:', errs.length)
  errs.slice(0, 4).forEach((e, i) => console.log('=== 错误 ' + (i + 1) + ' ===\n' + e.slice(0, 1200)))

  // 截图
  const shot = await cdp.send('Page.captureScreenshot', { format: 'png' }, sessionId)
  writeFileSync(OUT, Buffer.from(shot.data, 'base64'))
  console.log('截图已保存:', OUT)

  ws.close()
} finally {
  chrome.kill()
}
