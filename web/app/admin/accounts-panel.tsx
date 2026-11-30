import { ArrowLeft, ChevronRight, Search } from "lucide-react";
import Link from "next/link";
import { forbidden, notFound, redirect } from "next/navigation";
import { loginHref, userHref } from "@/lib/account-links";
import { agent } from "@/lib/catalog";
import { AccountRoleForm, PlayerBindingForm } from "./user-forms";
import { adminRequest } from "./session";

type Account = {
  account_id: string; username: string; nickname: string; is_admin: boolean; is_bootstrap: boolean; player_id: string | null;
};
type Player = { player_id: string; display_name: string | null; agent_id: string | null };
type Query = Record<string, string | string[] | undefined>;

async function readAdmin<T>(endpoint: string, destination: string): Promise<T> {
  const response = await adminRequest(endpoint);
  if (response.status === 401) redirect(loginHref(destination));
  if (response.status === 403) forbidden();
  if (response.status === 404 || response.status === 400) notFound();
  if (!response.ok) throw new Error("Account management request failed");
  return response.json();
}

export async function AccountsPanel({ query }: { query: Query }) {
  const q = typeof query.q === "string" ? query.q.trim().slice(0, 80) : "";
  const value = typeof query.page === "string" ? Number(query.page) : 1;
  const page = Number.isSafeInteger(value) && value > 0 && value < 2 ** 32 ? value : 1;
  const search = new URLSearchParams({ q, page: String(page) });
  const href = `/admin?tab=users&${search}`;
  if (typeof query.edit === "string") {
    const destination = `${href}&edit=${encodeURIComponent(query.edit)}`;
    const [account, players] = await Promise.all([
      readAdmin<Account>(`/admin/accounts/${encodeURIComponent(query.edit)}`, destination),
      readAdmin<Player[]>("/admin/players", destination),
    ]);
    const options = players.map(({ player_id, display_name, agent_id }) => ({
      id: player_id, name: display_name ?? (agent_id ? agent(agent_id).name : "选手"),
    }));
    return <>
      <Link href={href} className="admin-back"><ArrowLeft size={15} aria-hidden="true" />用户列表</Link>
      <h2><Link href={userHref(account.account_id)} className="community-link">{account.nickname}</Link></h2>
      <p className="admin-id">{account.username} · {account.is_admin ? "管理员" : "普通用户"}</p>
      <AccountRoleForm key={`role-${account.account_id}`} id={account.account_id} isAdmin={account.is_admin} bootstrap={account.is_bootstrap} />
      <PlayerBindingForm key={`binding-${account.account_id}-${account.player_id}`} id={account.account_id} playerId={account.player_id} players={options} />
    </>;
  }
  const result = await readAdmin<{ accounts: Account[]; has_more: boolean }>(`/admin/accounts?${search}`, href);
  const pageHref = (number: number) => `/admin?tab=users&${new URLSearchParams({ q, page: String(number) })}`;
  return <>
    <h2>用户</h2>
    <form action="/admin" className="community-actions admin-search-form">
      <input type="hidden" name="tab" value="users" />
      <label className="admin-search"><Search size={16} aria-hidden="true" />
        <input type="search" name="q" aria-label="搜索账号" placeholder="用户名或昵称" defaultValue={q} maxLength={80} />
      </label>
      <button className="button button-outline">搜索</button>
    </form>
    {result.accounts.length ? <ul className="admin-list">
      {result.accounts.map((account) => <li key={account.account_id}>
        <Link href={`${href}&edit=${account.account_id}`} prefetch={false}>
          <span>{account.nickname} <small>{account.username}</small></span>
          <small>{account.is_admin ? "管理员" : "普通用户"}</small>
          <ChevronRight size={16} aria-hidden="true" />
        </Link>
      </li>)}
    </ul> : <p className="admin-empty">没有匹配的用户</p>}
    {(page > 1 || result.has_more) && <nav className="community-actions admin-search-form" aria-label="用户分页">
      {page > 1 && <Link className="button button-outline" href={pageHref(page - 1)}>上一页</Link>}
      {result.has_more && <Link className="button button-outline" href={pageHref(page + 1)}>下一页</Link>}
    </nav>}
  </>;
}
