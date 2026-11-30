"use client";

import Link from "next/link";
import { useActionState, useState } from "react";
import { authenticate, saveProfile } from "@/app/account/actions";

export function CredentialsForm({ mode, destination }: { mode: "login" | "register"; destination: string }) {
  const registering = mode === "register";
  const label = registering ? "注册" : "登录";
  const [error, submit, pending] = useActionState(authenticate.bind(null, mode, destination), "");
  const [username, setUsername] = useState("");
  const alternate = registering ? "/login" : "/register";
  return <section className="panel account-panel" aria-labelledby="credentials-title">
    <h1 id="credentials-title" className="page-title">{label}</h1>
    <form action={submit} className="community-form">
      <label>用户名<input name="username" autoComplete="username" required value={username}
        onChange={(event) => setUsername(event.target.value)} /></label>
      <label>密码<input name="password" type="password" required autoComplete={registering ? "new-password" : "current-password"} /></label>
      {registering && <p className="subtle">用户名使用 3–32 个文字、数字、下划线或连字符。密码至少 8 个字符。</p>}
      {error && <p className="negative" role="alert">{error}</p>}
      <button className="button button-primary" disabled={pending}>{pending ? `${label}中…` : label}</button>
    </form>
    <Link className="community-link" href={`${alternate}?${new URLSearchParams({ next: destination })}`}>
      {registering ? "已有账号，去登录" : "注册账号"}
    </Link>
  </section>;
}

export function ProfileForm({ nickname, bio }: { nickname: string; bio: string }) {
  const [state, submit, pending] = useActionState(saveProfile, {});
  const [name, setName] = useState(nickname);
  const [intro, setIntro] = useState(bio);
  return <form action={submit} className="community-form">
    <label>昵称<input name="nickname" required value={name} onChange={(event) => setName(event.target.value)} /></label>
    <label>简介<textarea name="bio" rows={5} value={intro} onChange={(event) => setIntro(event.target.value)} /></label>
    {state.error && <p className="negative" role="alert">{state.error}</p>}
    {state.saved && !pending && <p className="positive" role="status">资料已保存</p>}
    <button className="button button-primary" disabled={pending}>{pending ? "保存中…" : "保存资料"}</button>
  </form>;
}
