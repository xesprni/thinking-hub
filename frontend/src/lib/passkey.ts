import {
  browserSupportsWebAuthn,
  type PublicKeyCredentialHint,
} from "@simplewebauthn/browser"
import { ApiError, errorMessage } from "./api"

export type StudioSession = {
  authenticated: boolean
  setupRequired: boolean
  origin: string
}

export type PasskeyDevice = "local" | "external"
export const passkeyHints: Record<PasskeyDevice, PublicKeyCredentialHint[]> = {
  local: ["client-device"],
  external: ["hybrid", "security-key"],
}

export const canUsePasskeys = () =>
  window.isSecureContext && browserSupportsWebAuthn()
export const unsupportedMessage =
  "请在支持通行密钥的 Safari、Chrome 或其他浏览器中打开写作台。公网需使用 HTTPS，本机请使用 localhost。"

// 使用服务端给出的挑战时限，避免让设备为已经过期的请求创建凭据。
export const challengeDeadline = (timeout?: number) =>
  performance.now() + (timeout ?? Infinity)

export function passkeyError(error: unknown, loginDevice?: PasskeyDevice) {
  if (error instanceof ApiError) return errorMessage(error)
  if (error instanceof Error) {
    if (error.name === "NotAllowedError" && loginDevice === "local")
      return "未完成本机验证。请确认本机密码管理器里有本站的通行密钥，或选择「使用手机或安全密钥」。"
    if (error.name === "NotAllowedError" || error.name === "AbortError")
      return "验证已取消或超时，可再试一次。"
    if (error.name === "InvalidStateError")
      return "该设备已保存此凭据，请重新打开写作台。"
    if (error.name === "SecurityError")
      return "请从部署时配置的站点域名打开写作台。"
    if (error.name === "NotSupportedError")
      return "此设备暂不支持所需的验证方式，请选择其他通行密钥设备。"
  }
  return "设备未能完成通行密钥验证，请重试。"
}
