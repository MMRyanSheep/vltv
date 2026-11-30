"use server";

import { revalidatePath } from "next/cache";
import { redirect } from "next/navigation";
import { loginHref } from "@/lib/account-links";
import { responseError, sessionRequest } from "@/lib/auth";
import type { CommentTarget } from "./types";

export async function postComment(target: CommentTarget, href: string, fromOlderPage: boolean, _error: string, form: FormData) {
  const response = await sessionRequest(`/comments/${target.kind}/${encodeURIComponent(target.id)}`, {
    method: "POST", body: JSON.stringify({ body: form.get("body") }),
  }).catch(() => null);
  if (response?.status === 401) redirect(loginHref(`${href}#comments`));
  if (!response?.ok) return responseError(response, "评论发布失败");
  revalidatePath(href.split("?")[0]);
  if (fromOlderPage) redirect(`${href}#comments`);
  return "";
}

export async function deleteComment(id: string, href: string, _error: string) {
  const response = await sessionRequest(`/comments/${encodeURIComponent(id)}`, { method: "DELETE" }).catch(() => null);
  if (response?.status === 401) redirect(loginHref(`${href}#comments`));
  if (response?.status !== 404 && !response?.ok) return responseError(response, "评论删除失败");
  revalidatePath(href.split("?")[0]);
  return "";
}
