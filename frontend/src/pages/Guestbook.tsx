import { useRef, useState, type FormEvent } from "react"
import { PenLine } from "lucide-react"
import { GuestbookEntries, useGuestbook } from "@/components/GuestbookEntries"
import { useTitle } from "@/components/common"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Textarea } from "@/components/ui/textarea"
import { errorMessage, write } from "@/lib/api"
import { endpoints, limits } from "@/lib/site"
import "@/styles/guestbook.css"

export default function Guestbook() {
  useTitle("留言板")
  const list = useGuestbook()
  const [nickname, setNickname] = useState("")
  const [body, setBody] = useState("")
  const [busy, setBusy] = useState(false)
  const [status, setStatus] = useState("")
  const [error, setError] = useState("")
  const lastAttempt = useRef<{
    requestId: string
    nickname: string
    body: string
  } | null>(null)
  const nameLength = Array.from(nickname.trim()).length
  const bodyLength = Array.from(body.trim()).length
  const longName = nameLength > limits.guestNameChars
  const longBody = bodyLength > limits.guestMessageChars

  async function publish(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (busy || !bodyLength || longName || longBody) return
    setBusy(true)
    setStatus("")
    setError("")
    try {
      const name = nickname.trim()
      const text = body.trim()
      if (
        lastAttempt.current?.nickname !== name ||
        lastAttempt.current.body !== text
      ) {
        lastAttempt.current = {
          requestId: crypto.randomUUID(),
          nickname: name,
          body: text,
        }
      }
      await write(endpoints.guestbook, "POST", lastAttempt.current)
      lastAttempt.current = null
      setBody("")
      setStatus("留言已发布。")
      list.setPage(1)
      list.refresh()
    } catch (e) {
      setError(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="wrap document-page guestbook-page">
      <header className="page-head">
        <h1>留言板</h1>
        <p>聊聊读过的手记，也可以打个招呼。留言发布后，所有读者都能看到。</p>
      </header>
      <div className="guestbook-layout">
        <form
          className="guestbook-form"
          aria-labelledby="guestbook-form-title"
          onSubmit={publish}
          onChange={() => {
            setStatus("")
            setError("")
          }}
        >
          <h2 id="guestbook-form-title">写留言</h2>
          <div className="field">
            <label htmlFor="guest-nickname">
              昵称 <span className="field-help">（选填）</span>
            </label>
            <Input
              id="guest-nickname"
              autoComplete="nickname"
              placeholder="匿名访客"
              value={nickname}
              disabled={busy}
              aria-invalid={longName}
              aria-describedby={longName ? "guest-name-limit" : undefined}
              onChange={(e) => setNickname(e.target.value)}
            />
            {longName && (
              <span className="form-error" id="guest-name-limit">
                昵称最多 {limits.guestNameChars} 个字。
              </span>
            )}
          </div>
          <div className="field">
            <div className="field-heading">
              <label htmlFor="guest-body">留言内容</label>
              <span
                className={longBody ? "form-error" : "field-count"}
                id="guest-body-count"
              >
                {bodyLength} / {limits.guestMessageChars} 字
              </span>
            </div>
            <Textarea
              id="guest-body"
              rows={4}
              required
              disabled={busy}
              value={body}
              aria-invalid={longBody}
              aria-describedby="guest-body-count"
              onChange={(e) => setBody(e.target.value)}
            />
          </div>
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
          <div className="guestbook-submit">
            <Button
              type="submit"
              disabled={busy || !bodyLength || longName || longBody}
            >
              <PenLine /> {busy ? "正在发布…" : "发布留言"}
            </Button>
            <span role="status">{status}</span>
          </div>
        </form>
        <GuestbookEntries list={list} />
      </div>
    </div>
  )
}
