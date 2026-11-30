"use server";

import { revalidatePath } from "next/cache";
import { redirect } from "next/navigation";
import { userHref } from "@/lib/account-links";
import { responseError as errorMessage } from "@/lib/auth";
import { adminRequest } from "./session";

export async function updateAccount(id: string, section: "role" | "player", role: { is_admin: boolean } | null,
  _state: { error?: string; saved?: boolean }, form: FormData): Promise<{ error?: string; saved?: boolean }> {
  const playerId = form.get("player_id");
  if (section === "player" && typeof playerId !== "string") return { error: "请选择选手" };
  const response = await adminRequest(`/admin/accounts/${encodeURIComponent(id)}/${section}`, {
    method: "PATCH", body: JSON.stringify(section === "role" ? role : { player_id: playerId || null }),
  }).catch(() => null);
  if (response?.status === 401) redirect(`/admin?tab=users&edit=${encodeURIComponent(id)}`);
  if (!response?.ok) return { error: await errorMessage(response, "用户更新失败") };
  revalidatePath("/admin");
  if (section === "player") {
    revalidatePath(userHref(id));
    revalidatePath("/players/[id]", "page");
  }
  return { saved: true };
}

export async function saveName(tab: "players" | "maps", id: string, _error: string, form: FormData) {
  const path = tab === "maps" ? "/admin/maps" : `/admin/players/${encodeURIComponent(id)}`;
  const response = await adminRequest(path, {
    method: "PATCH",
    body: JSON.stringify({ id, name: form.get("name") }),
  }).catch(() => null);
  if (response?.status === 401) redirect("/admin");
  if (!response?.ok) return errorMessage(response, "保存失败");
  revalidatePath("/", "layout");
  redirect(`/admin?tab=${tab}`);
}

export async function saveWeeklyPlayer(_error: string, form: FormData) {
  const selection = form.get("change") === "clear" ? null : {
    player_id: form.get("player_id"),
    reason: form.get("reason"),
    highlight: form.get("highlight"),
  };
  const response = await adminRequest("/admin/player-of-the-week", {
    method: "PUT",
    body: JSON.stringify(selection),
  }).catch(() => null);
  if (response?.status === 401) redirect("/admin");
  if (!response?.ok) return errorMessage(response, "每周最佳选手保存失败");
  revalidatePath("/");
  revalidatePath("/admin");
  redirect("/admin?tab=weekly");
}

export async function saveImage(tab: "players" | "maps" | "event-teams", id: string, _state: { error?: string; saved?: boolean }, form: FormData) {
  const image = form.get("image");
  if (!(image instanceof File) || !image.size) return { error: "请先选择图片" };
  if (image.size > 5 * 1024 * 1024) return { error: "图片大小不能超过 5 MB" };

  const response = await adminRequest(`/admin/${tab}/${encodeURIComponent(id)}/image`, {
    method: "PUT", headers: { "Content-Type": "application/octet-stream" }, body: image,
  }).catch(() => null);
  if (response?.status === 401) redirect("/admin");
  if (!response?.ok) return { error: await errorMessage(response, "图片保存失败") };
  revalidatePath("/", "layout");
  return { saved: true };
}
