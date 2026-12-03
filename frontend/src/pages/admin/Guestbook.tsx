import { useRef, useState } from "react"
import { Link } from "react-router"
import { ChevronLeft } from "lucide-react"
import {
  GuestbookEntries,
  useGuestbook,
  type GuestMessage,
} from "@/components/GuestbookEntries"
import { useTitle } from "@/components/common"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogTitle,
} from "@/components/ui/dialog"
import { errorMessage, write } from "@/lib/api"
import { endpoints, paths } from "@/lib/site"
import "@/styles/guestbook.css"

export default function GuestbookManager() {
  useTitle("留言管理")
  const list = useGuestbook()
  const [selected, setSelected] = useState<GuestMessage | null>(null)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState("")
  const [status, setStatus] = useState("")
  const opener = useRef<HTMLButtonElement>(null)
  const heading = useRef<HTMLHeadingElement>(null)

  async function remove() {
    if (!selected || busy) return
    setBusy(true)
    setError("")
    try {
      await write(endpoints.adminMessage(selected.id), "DELETE")
      opener.current = null
      setSelected(null)
      setStatus("留言已删除。")
      list.refresh()
    } catch (e) {
      setError(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="wrap document-page guestbook-manager">
      <Link className="back-link" to={paths.admin}>
        <ChevronLeft /> 返回写作台
      </Link>
      <header className="page-head">
        <h1 ref={heading} tabIndex={-1}>
          留言管理
        </h1>
      </header>
      <p className="guestbook-feedback" role="status">
        {status}
      </p>
      <GuestbookEntries
        list={list}
        onRemove={(message, trigger) => {
          opener.current = trigger
          setError("")
          setStatus("")
          setSelected(message)
        }}
      />
      <Dialog
        open={Boolean(selected)}
        onOpenChange={(open) => {
          if (!open && !busy) setSelected(null)
        }}
      >
        <DialogContent
          className="journal-dialog"
          onCloseAutoFocus={(event) => {
            event.preventDefault()
            const target = opener.current?.isConnected
              ? opener.current
              : heading.current
            target?.focus({ preventScroll: true })
          }}
        >
          <DialogTitle>删除这条留言？</DialogTitle>
          <DialogDescription>
            删除后，{selected?.nickname}的这条留言将从留言板移除。
          </DialogDescription>
          <blockquote className="guestbook-quote">{selected?.body}</blockquote>
          {error && (
            <p className="form-error" role="alert">
              {error}
            </p>
          )}
          <DialogFooter>
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setSelected(null)}
            >
              取消
            </Button>
            <Button variant="destructive" disabled={busy} onClick={remove}>
              确认删除
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  )
}
