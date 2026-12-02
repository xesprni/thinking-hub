import { useEffect, useState } from "react"
import { useOutletContext } from "react-router"
import { Fingerprint, RotateCw } from "lucide-react"
import {
  startRegistration,
  WebAuthnAbortService,
  type PublicKeyCredentialCreationOptionsJSON,
  type RegistrationResponseJSON,
} from "@simplewebauthn/browser"
import { Button } from "@/components/ui/button"
import { useTitle } from "@/components/common"
import { ApiError, request, write } from "@/lib/api"
import {
  canUsePasskeys,
  challengeDeadline,
  passkeyError,
  passkeyHints,
  unsupportedMessage,
  type PasskeyDevice,
  type StudioSession,
} from "@/lib/passkey"
import { endpoints } from "@/lib/site"

type Options = { publicKey: PublicKeyCredentialCreationOptionsJSON }
export function SetupPage() {
  useTitle("初始化写作台")
  const { onSetupComplete } = useOutletContext<{
    onSetupComplete: () => void
  }>()
  const [ticket, setTicket] = useState(
    () => window.location.hash.slice(1) || undefined,
  )
  const needsLink = window.location.protocol === "https:" && !ticket
  const supported = canUsePasskeys()
  const [challenge, setChallenge] = useState<
    (Options & { expires: number }) | null
  >(null)
  const [deviceKey, setDeviceKey] = useState<RegistrationResponseJSON | null>(
    null,
  )
  const [revision, refresh] = useState(0)
  const [activeDevice, setActiveDevice] = useState<PasskeyDevice | null>(null)
  const [error, setError] = useState("")
  const disabled = !challenge || activeDevice !== null

  useEffect(() => {
    // 公网凭证放在 URL 片段内，进入页面立即从地址栏移除，不写入本地存储。
    function readLink() {
      const fragment = window.location.hash.slice(1)
      if (!fragment) return
      setTicket(fragment)
      setError("")
      window.history.replaceState(
        window.history.state,
        "",
        window.location.pathname + window.location.search,
      )
    }
    readLink()
    window.addEventListener("hashchange", readLink)
    return () => window.removeEventListener("hashchange", readLink)
  }, [])
  useEffect(() => {
    if (!supported || needsLink) return
    const controller = new AbortController()
    setChallenge(null)
    setDeviceKey(null)
    // 提前申请挑战，Safari 可在点击事件中直接打开系统凭据界面。
    request<Options>(endpoints.passkey.setupOptions, {
      method: "POST",
      signal: controller.signal,
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ ticket }),
    })
      .then((options) => {
        if (!controller.signal.aborted)
          setChallenge({
            ...options,
            expires: challengeDeadline(options.publicKey.timeout),
          })
      })
      .catch((err) => {
        if (controller.signal.aborted) return
        if (err instanceof ApiError && err.status === 409) onSetupComplete()
        else setError(passkeyError(err))
      })
    return () => {
      controller.abort()
      WebAuthnAbortService.cancelCeremony()
    }
  }, [ticket, needsLink, supported, revision, onSetupComplete])

  async function enroll(device: PasskeyDevice) {
    if (!challenge || activeDevice) return
    if (!deviceKey && performance.now() >= challenge.expires) {
      setError("验证请求已更新，请再次点击创建。")
      refresh((n) => n + 1)
      return
    }
    setActiveDevice(device)
    setError("")
    try {
      const response =
        deviceKey ??
        (await startRegistration({
          optionsJSON: {
            ...challenge.publicKey,
            hints: passkeyHints[device],
            authenticatorSelection: {
              ...challenge.publicKey.authenticatorSelection,
              authenticatorAttachment:
                device === "local" ? "platform" : "cross-platform",
            },
          },
        }))
      setDeviceKey(response)
      await write(endpoints.passkey.setupVerify, "POST", response)
      onSetupComplete()
    } catch (err) {
      if (err instanceof ApiError) {
        const state = await request<StudioSession>(endpoints.session).catch(
          () => null,
        )
        if (state && !state.setupRequired) {
          onSetupComplete()
          return
        }
        if (err.status === 410 || err.status === 422) refresh((n) => n + 1)
      }
      setError(passkeyError(err))
    } finally {
      setActiveDevice(null)
    }
  }

  return (
    <section className="lock-page">
      <div className="lock-card setup-card">
        <div className="lock-icon">
          <Fingerprint size={28} />
        </div>
        <h1>初始化写作台</h1>
        <p>
          创建作者通行密钥，今后就可以使用 Touch ID、设备解锁或安全密钥登录。
        </p>
        {!supported ? (
          <p role="alert" className="form-error">
            {unsupportedMessage}
          </p>
        ) : needsLink ? (
          <p className="field-help">
            请打开部署机器数据目录中 <code>setup-url.txt</code>{" "}
            里的专属链接，完成首次绑定。
          </p>
        ) : (
          <div className="unlock-form">
            {error && (
              <p role="alert" className="form-error">
                {error}
              </p>
            )}
            {!challenge && error ? (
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
                  onClick={() => enroll("local")}
                >
                  <Fingerprint />
                  {deviceKey
                    ? "完成绑定"
                    : activeDevice === "local"
                      ? "等待本机确认…"
                      : "在本机创建通行密钥"}
                </Button>
                {!deviceKey && (
                  <Button
                    type="button"
                    variant="link"
                    disabled={disabled}
                    onClick={() => enroll("external")}
                  >
                    {activeDevice === "external"
                      ? "等待设备确认…"
                      : "使用手机或安全密钥"}
                  </Button>
                )}
              </>
            )}
          </div>
        )}
      </div>
    </section>
  )
}
