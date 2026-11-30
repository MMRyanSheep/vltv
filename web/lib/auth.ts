import { cache } from "react";
import { cookies } from "next/headers";
import { apiUrl } from "./api";

export const sessionCookie = "vltv_session";

export type Viewer = {
  account_id: string;
  username: string;
  nickname: string;
  bio: string;
  is_admin: boolean;
};

export type UserProfile = Pick<Viewer, "account_id" | "nickname" | "bio"> & {
  player_id: string | null;
  player_name: string | null;
};

export async function sessionRequest(path: string, init?: RequestInit, timeout = 8000) {
  const token = (await cookies()).get(sessionCookie)?.value;
  const headers = new Headers(init?.headers);
  if (token) headers.set("Authorization", `Bearer ${token}`);
  if (init?.body && !headers.has("Content-Type")) headers.set("Content-Type", "application/json");
  return fetch(apiUrl(path), {
    ...init, headers, cache: "no-store", redirect: "error", signal: AbortSignal.timeout(timeout),
  });
}

export const currentViewer = cache(async (): Promise<Viewer | null> => {
  if (!(await cookies()).has(sessionCookie)) return null;
  const response = await sessionRequest("/auth/session");
  if (response.status === 401) return null;
  if (!response.ok) throw new Error("Session lookup failed");
  return response.json();
});

export async function responseError(response: Response | null, fallback: string): Promise<string> {
  if (!response) return "无法连接战绩服务";
  const data = await response.json().catch(() => null);
  return typeof data?.error === "string" ? data.error : fallback;
}
