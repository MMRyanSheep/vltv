"use client";

import Link from "next/link";
import { useActionState, useState } from "react";
import { updateAccount } from "./actions";

export function AccountRoleForm({ id, isAdmin, bootstrap }: { id: string; isAdmin: boolean; bootstrap: boolean }) {
  const [state, submit, pending] = useActionState(updateAccount.bind(null, id, "role", { is_admin: !isAdmin }), {});
  return bootstrap ? <p className="admin-hint admin-search-form">初始管理员保留管理权限。</p> : <form action={submit} className="admin-form">
    <button className="button button-outline" disabled={pending}>
      {pending ? "更新中…" : isAdmin ? "撤销管理标签" : "授予管理标签"}
    </button>
    <Status state={state} />
  </form>;
}

export function PlayerBindingForm({ id, playerId, players }: {
  id: string; playerId: string | null; players: { id: string; name: string }[];
}) {
  const [state, submit, pending] = useActionState(updateAccount.bind(null, id, "player", null), {});
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState("");
  const search = query.trim().toLowerCase();
  const visible = players.filter((player) => player.id === selected ||
    player.id.includes(search) || player.name.toLowerCase().includes(search));
  const bound = players.find((player) => player.id === playerId);
  return <form action={submit} className="admin-form">
    {playerId ? <>
      <p>已绑定选手 <Link className="community-link" href={`/players/${playerId}`}>{bound?.name ?? playerId}</Link></p>
      <input type="hidden" name="player_id" value="" />
      <button className="button button-outline" disabled={pending}>{pending ? "解绑中…" : "解除绑定"}</button>
    </> : <>
      <label>搜索选手<input type="search" value={query} placeholder="名称或选手 ID" onChange={(event) => setQuery(event.target.value)} /></label>
      <div className="admin-form-field">
        <label htmlFor="account-player">绑定选手</label>
        <select id="account-player" name="player_id" required value={selected} onChange={(event) => setSelected(event.target.value)}>
          <option value="">选择选手</option>
          {visible.map((player) => <option key={player.id} value={player.id}>{player.name} · #{player.id.slice(0, 8)}</option>)}
        </select>
      </div>
      <button className="button button-primary" disabled={pending || !selected}>{pending ? "绑定中…" : "绑定选手"}</button>
    </>}
    <Status state={state} />
  </form>;
}

function Status({ state }: { state: { error?: string; saved?: boolean } }) {
  return state.error ? <p className="negative" role="alert">{state.error}</p>
    : state.saved ? <p className="positive" role="status">已保存</p> : null;
}
