import Link from "next/link";
import { apiUrl } from "@/lib/api";
import { dateLabel, timeLabel } from "@/lib/archive";
import { loginHref, userHref } from "@/lib/account-links";
import { currentViewer } from "@/lib/auth";
import { deleteComment, postComment } from "./actions";
import { CommentForm, DeleteCommentForm } from "./forms";
import type { CommentPage, CommentTarget } from "./types";

export async function Discussion({ target, href, before }: {
  target: CommentTarget; href: string; before?: string | string[];
}) {
  const cursor = typeof before === "string" ? before : undefined;
  const url = apiUrl(`/comments/${target.kind}/${encodeURIComponent(target.id)}`);
  if (cursor) url.searchParams.set("before", cursor);
  const [viewer, response] = await Promise.all([
    currentViewer().catch(() => null),
    fetch(url, { cache: "no-store", signal: AbortSignal.timeout(5000) }).catch(() => null),
  ]);
  const page: CommentPage | null = response?.ok ? await response.json() : null;
  const top = `${href}#comments`;
  const next = page?.next ? `${href}${href.includes("?") ? "&" : "?"}${new URLSearchParams({ commentsBefore: page.next })}#comments` : null;
  return <section className="panel discussion" id="comments" aria-labelledby="discussion-title">
    <h2 id="discussion-title" className="page-title">评论</h2>
    {page ? <>
      {viewer ? <CommentForm action={postComment.bind(null, target, href, Boolean(cursor))} />
        : <p className="subtle"><Link href={loginHref(top)} className="community-link">登录</Link>后发表评论</p>}
      {page.comments.length ? <ul className="comments-list">
        {page.comments.map((comment) => <li key={comment.comment_id}>
          <div className="comment-meta">
            <Link className="community-link" href={userHref(comment.author_id)}>{comment.nickname}</Link>
            <time className="subtle" dateTime={comment.created_at}>{dateLabel(comment.created_at)} {timeLabel(comment.created_at)}</time>
            {viewer && (viewer.is_admin || viewer.account_id === comment.author_id) &&
              <DeleteCommentForm action={deleteComment.bind(null, comment.comment_id, href)} />}
          </div>
          <p className="community-text">{comment.body}</p>
        </li>)}
      </ul> : <p className="subtle">{cursor ? "没有更早的评论" : "暂无评论"}</p>}
      {(cursor || next) && <nav className="community-actions" aria-label="评论分页">
        {cursor && <Link className="button button-outline" href={top}>最新评论</Link>}
        {next && <Link className="button button-outline" href={next}>更早的评论</Link>}
      </nav>}
    </> : cursor && response?.status === 400
      ? <Link className="community-link" href={top}>返回最新评论</Link>
      : <p className="subtle">暂时无法加载评论</p>}
  </section>;
}
