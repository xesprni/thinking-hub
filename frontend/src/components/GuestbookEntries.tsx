import { useState } from "react"
import { Trash2 } from "lucide-react"
import { Button } from "./ui/button"
import { Failure, Pager } from "./common"
import { useResource } from "@/lib/api"
import { endpoints, site } from "@/lib/site"

export type GuestMessage = {
  id: number
  nickname: string
  body: string
  createdAt: number
}

type MessagePage = {
  messages: GuestMessage[]
  total: number
  page: number
  pages: number
}

const timestamp = new Intl.DateTimeFormat(site.locale, {
  timeZone: site.timeZone,
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
})

export function useGuestbook() {
  const [page, setPage] = useState(1)
  const [revision, setRevision] = useState(0)
  const result = useResource<MessagePage>(
    `${endpoints.guestbook}?page=${page}`,
    revision,
  )
  return { ...result, setPage, refresh: () => setRevision((n) => n + 1) }
}

export function GuestbookEntries({
  list,
  onRemove,
}: {
  list: ReturnType<typeof useGuestbook>
  onRemove?: (message: GuestMessage, trigger: HTMLButtonElement) => void
}) {
  const { data, error, refresh, setPage } = list
  return (
    <section
      className="guestbook-entries"
      aria-labelledby="guestbook-entries-title"
    >
      <header>
        <h2 id="guestbook-entries-title">读者留言</h2>
        {data && <span className="field-help">共 {data.total} 条</span>}
      </header>
      {error ? (
        <Failure error={error} retry={refresh} />
      ) : !data ? (
        <p className="guestbook-note" role="status">
          正在读取留言…
        </p>
      ) : !data.total ? (
        <p className="guestbook-note">
          {onRemove ? "还没有留言。" : "还没有留言，来写下第一条吧。"}
        </p>
      ) : (
        <>
          <ol className="guestbook-messages">
            {data.messages.map((message) => (
              <li key={message.id}>
                <div className="guestbook-byline">
                  <strong dir="auto">{message.nickname}</strong>
                  <time dateTime={new Date(message.createdAt).toISOString()}>
                    {timestamp.format(message.createdAt)}
                  </time>
                  {onRemove && (
                    <Button
                      variant="ghost"
                      size="sm"
                      className="action-delete"
                      aria-label={`删除${message.nickname}的留言`}
                      onClick={(e) => onRemove(message, e.currentTarget)}
                    >
                      <Trash2 /> 删除
                    </Button>
                  )}
                </div>
                <p dir="auto">{message.body}</p>
              </li>
            ))}
          </ol>
          <Pager
            page={data.page}
            pages={data.pages}
            label="留言分页"
            onChange={setPage}
          />
        </>
      )}
    </section>
  )
}
