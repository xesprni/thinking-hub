// 在样式表绘制前应用外观偏好，Safari 刷新时也不会先闪过浅色页面。
;(() => {
  const key = "shanwai.appearance"
  const modes = ["system", "light", "dark"]
  const query = window.matchMedia("(prefers-color-scheme: dark)")
  const colors = { light: "#f8f8f3", dark: "#000000" }
  let mode = "system"
  function read() {
    try {
      const value = localStorage.getItem(key)
      mode = modes.includes(value) ? value : "system"
    } catch {
      mode = "system"
    }
  }
  function apply() {
    const resolved =
      mode === "system" ? (query.matches ? "dark" : "light") : mode
    document.documentElement.dataset.theme = resolved
    document
      .querySelector('meta[name="theme-color"]')
      ?.setAttribute("content", colors[resolved])
    window.dispatchEvent(new Event("journal-appearance"))
  }
  read()
  apply()
  query.addEventListener("change", apply)
  window.addEventListener("storage", (event) => {
    if (event.key === key || event.key === null) {
      read()
      apply()
    }
  })
  window.journalTheme = {
    get: () => mode,
    set(value) {
      if (!modes.includes(value)) return
      mode = value
      try {
        localStorage.setItem(key, value)
      } catch {
        /* 私密浏览限制存储时，偏好仍在当前页面生效。 */
      }
      apply()
    },
    subscribe(callback) {
      window.addEventListener("journal-appearance", callback)
      return () => window.removeEventListener("journal-appearance", callback)
    },
  }
})()
