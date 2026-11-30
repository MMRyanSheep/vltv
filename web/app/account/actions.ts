"use server";

import { revalidatePath } from "next/cache";
import { cookies, headers } from "next/headers";
import { redirect } from "next/navigation";
import { loginHref, safeReturn, userHref } from "@/lib/account-links";
import { currentViewer, responseError, sessionCookie, sessionRequest } from "@/lib/auth";

export async function authenticate(mode: "login" | "register", destination: string, _error: string, form: FormData) {
  const response = await sessionRequest(mode === "register" ? "/auth/register" : "/auth/session", {
    method: "POST",
    body: JSON.stringify({ username: form.get("username"), password: form.get("password") }),
  }).catch(() => null);
  if (!response?.ok) return responseError(response, mode === "register" ? "注册失败" : "登录失败");
  const { token, max_age } = await response.json() as { token: string; max_age: number };
  const requestHeaders = await headers();
  const protocol = requestHeaders.get("x-forwarded-proto") ?? requestHeaders.get("origin")?.split(":")[0];
  const secure = protocol !== "http";
  (await cookies()).set(sessionCookie, token, { httpOnly: true, secure, sameSite: "lax", path: "/", maxAge: max_age });
  redirect(safeReturn(destination));
}

export async function signOut() {
  const response = await sessionRequest("/auth/session", { method: "DELETE" });
  if (!response.ok && response.status !== 401) throw new Error("Sign-out failed");
  (await cookies()).set(sessionCookie, "", { path: "/", maxAge: 0 });
  redirect("/");
}

export async function saveProfile(_state: { error?: string; saved?: boolean }, form: FormData): Promise<{ error?: string; saved?: boolean }> {
  const viewer = await currentViewer();
  if (!viewer) redirect(loginHref("/account"));
  const response = await sessionRequest("/account", {
    method: "PATCH", body: JSON.stringify({ nickname: form.get("nickname"), bio: form.get("bio") }),
  }).catch(() => null);
  if (response?.status === 401) redirect(loginHref("/account"));
  if (!response?.ok) return { error: await responseError(response, "资料保存失败") };
  revalidatePath("/account");
  revalidatePath(userHref(viewer.account_id));
  return { saved: true };
}
