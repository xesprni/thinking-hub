import { useCallback, useEffect, useState } from "react"
import { Navigate, Outlet, useLocation } from "react-router"
import { Fingerprint } from "lucide-react"
import { Failure, Loading, useTitle } from "@/components/common"
import { useResource } from "@/lib/api"
import type { StudioSession } from "@/lib/passkey"
import { endpoints, paths } from "@/lib/site"
import { PasskeyLogin } from "./PasskeyLogin"

export function AdminGate() {
  const [revision, refresh] = useState(0)
  const [justEnrolled, setJustEnrolled] = useState(false)
  const { pathname } = useLocation()
  const { data, error } = useResource<StudioSession>(
    endpoints.session,
    revision,
  )
  const canonical = data?.origin
  const onSetupComplete = useCallback(() => {
    setJustEnrolled(true)
    refresh((n) => n + 1)
  }, [])
  useTitle("写作台")
  useEffect(() => {
    // 仅后台使用固定的 WebAuthn 来源。旧的回环 IP 书签也能进入正确的绑定页面。
    if (canonical && canonical !== window.location.origin) {
      const target = new URL(canonical)
      target.pathname = window.location.pathname
      target.search = window.location.search
      target.hash = window.location.hash
      window.location.replace(target.href)
    }
  }, [canonical])
  if (error)
    return <Failure error={error} retry={() => refresh((n) => n + 1)} />
  if (!data || canonical !== window.location.origin) return <Loading />
  if (data.setupRequired) {
    if (pathname !== paths.adminSetup)
      return <Navigate to={paths.adminSetup} replace />
    return <Outlet context={{ onSetupComplete }} />
  }
  if (pathname === paths.adminSetup)
    return <Navigate to={paths.admin} replace />
  if (!data.authenticated)
    return (
      <section className="lock-page">
        <div className="lock-card">
          <div className="lock-icon">
            <Fingerprint size={27} />
          </div>
          <h1>写作台</h1>
          <p>
            {justEnrolled
              ? "通行密钥已创建。验证一次，即可进入写作台。"
              : "使用已绑定的通行密钥，继续编辑和发布手记。"}
          </p>
          <PasskeyLogin
            onSuccess={() => {
              setJustEnrolled(false)
              refresh((n) => n + 1)
            }}
          />
        </div>
      </section>
    )
  return <Outlet context={{ onLogout: () => refresh((n) => n + 1) }} />
}
