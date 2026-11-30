import Link from "next/link";
import { redirect } from "next/navigation";
import { ProfileForm } from "@/components/account-forms";
import { loginHref, userHref } from "@/lib/account-links";
import { currentViewer } from "@/lib/auth";
import { signOut } from "./actions";

export const metadata = { title: "我的账号" };

export default async function AccountPage() {
  const viewer = await currentViewer();
  if (!viewer) redirect(loginHref("/account"));
  return <section className="panel account-panel" aria-labelledby="account-title">
    <h1 id="account-title" className="page-title">我的账号</h1>
    <p className="subtle">用户名 {viewer.username}</p>
    <ProfileForm nickname={viewer.nickname} bio={viewer.bio} />
    <div className="community-actions">
      <Link className="community-link" href={userHref(viewer.account_id)}>查看公开主页</Link>
      <form action={signOut}><button className="button button-outline">退出登录</button></form>
    </div>
  </section>;
}
