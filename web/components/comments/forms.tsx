"use client";

import { useActionState, useState } from "react";

export function CommentForm({ action }: { action: (error: string, form: FormData) => Promise<string> }) {
  const [body, setBody] = useState("");
  const [error, submit, pending] = useActionState(async (previous: string, form: FormData) => {
    const result = await action(previous, form);
    if (!result) setBody("");
    return result;
  }, "");
  const length = Array.from(body.trim()).length;
  return <form action={submit} className="community-form">
    <label>发表评论<textarea name="body" rows={3} required value={body} disabled={pending}
      aria-describedby="comment-length" onChange={(event) => setBody(event.target.value)} /></label>
    <div className="community-actions">
      <button className="button button-primary" disabled={pending || length === 0 || length > 1000}>
        {pending ? "发布中…" : "发布评论"}
      </button>
      <small id="comment-length" className={length > 1000 ? "negative" : "subtle"}>{length} / 1000</small>
    </div>
    {error && <p className="negative" role="alert">{error}</p>}
  </form>;
}

export function DeleteCommentForm({ action }: { action: (error: string) => Promise<string> }) {
  const [error, submit, pending] = useActionState(action, "");
  return <>
    <form action={submit}>
      <button className="button button-outline" disabled={pending} aria-label="删除此评论">{pending ? "删除中…" : "删除"}</button>
    </form>
    {error && <p className="negative" role="alert">{error}</p>}
  </>;
}
