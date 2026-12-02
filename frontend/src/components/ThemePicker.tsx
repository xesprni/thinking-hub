import { useSyncExternalStore } from "react"
import { Moon, Sun } from "lucide-react"

type Theme = "system" | "light" | "dark"
declare global {
  interface Window {
    journalTheme: {
      get: () => Theme
      set: (mode: Theme) => void
      subscribe: (cb: () => void) => () => void
    }
  }
}
const isDark = () => document.documentElement.dataset.theme === "dark"

export function ThemePicker() {
  const dark = useSyncExternalStore(window.journalTheme.subscribe, isDark)
  const label = dark ? "切换到浅色模式" : "切换到深色模式"
  return (
    <button
      type="button"
      className="theme-picker"
      title={label}
      aria-label={label}
      onClick={() => window.journalTheme.set(dark ? "light" : "dark")}
    >
      {dark ? <Sun aria-hidden="true" /> : <Moon aria-hidden="true" />}
    </button>
  )
}
