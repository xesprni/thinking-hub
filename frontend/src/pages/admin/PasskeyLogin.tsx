import { useEffect, useState } from "react"
import { Fingerprint, RotateCw } from "lucide-react"
import {
  startAuthentication,
  WebAuthnAbortService,
  type PublicKeyCredentialRequestOptionsJSON,
} from "@simplewebauthn/browser"
import { Button } from "@/components/ui/button"
import { request, write } from "@/lib/api"
import {
  canUsePasskeys,
  challengeDeadline,
  passkeyError,
  passkeyHints,
  unsupportedMessage,
  type PasskeyDevice,
} from "@/lib/passkey"
import { endpoints } from "@/lib/site"

type Challenge = {
  options: PublicKeyCredentialRequestOptionsJSON
  expires: number
}

export function PasskeyLogin({ onSuccess }: { onSuccess: () => void }) {
  const [challenge, setChallenge] = useState<Challenge | null>(null)
  const [revision, refresh] = useState(0)
  const [activeDevice, setActiveDevice] = useState<PasskeyDevice | null>(null)
  const [error, setError] = useState("")
  const [loadFailed, setLoadFailed] = useState(false)
  const supported = canUsePasskeys()
  const disabled = !challenge || activeDevice !== null
  useEffect(() => {
    if (!supported) return
    const controller = new AbortController()
    setChallenge(null)
    setLoadFailed(false)
    // 提前取挑战；点击登录时直接调用系统认证器，保留 Safari 的用户手势。
    request<{ publicKey: PublicKeyCredentialRequestOptionsJSON }>(
      endpoints.passkey.loginOptions,
      { method: "POST", signal: controller.signal },
    )
      .then(({ publicKey }) => {
        if (!controller.signal.aborted)
          setChallenge({
            options: publicKey,
            expires: challengeDeadline(publicKey.timeout),
          })
      })
      .catch((e) => {
        if (!controller.signal.aborted) {
          setError(passkeyError(e))
          setLoadFailed(true)
        }
      })
    return () => {
      controller.abort()
      WebAuthnAbortService.cancelCeremony()
    }
  }, [revision, supported])

  async function signIn(device: PasskeyDevice) {
    if (!challenge || activeDevice) return
    if (performance.now() >= challenge.expires) {
      setError("已重新请求验证，请再次点击登录。")
      refresh((n) => n + 1)
      return
    }
    setActiveDevice(device)
    setError("")
    try {
      const response = await startAuthentication({
        optionsJSON: { ...challenge.options, hints: passkeyHints[device] },
      })
      await write(endpoints.passkey.loginVerify, "POST", response)
      onSuccess()
    } catch (e) {
      setError(passkeyError(e, device))
      refresh((n) => n + 1)
    } finally {
      setActiveDevice(null)
    }
  }

  if (!supported)
    return (
      <p className="form-error" role="alert">
        {unsupportedMessage}
      </p>
    )
  return (
    <div className="unlock-form">
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {loadFailed ? (
        <Button
          variant="outline"
          onClick={() => {
            setError("")
            refresh((n) => n + 1)
          }}
        >
          <RotateCw />
          重新获取验证请求
        </Button>
      ) : (
        <>
          <Button
            type="button"
            disabled={disabled}
            onClick={() => signIn("local")}
          >
            <Fingerprint />
            {activeDevice === "local" ? "等待本机验证…" : "使用本机通行密钥"}
          </Button>
          <Button
            type="button"
            variant="link"
            disabled={disabled}
            onClick={() => signIn("external")}
          >
            {activeDevice === "external"
              ? "等待设备验证…"
              : "使用手机或安全密钥"}
          </Button>
        </>
      )}
    </div>
  )
}
