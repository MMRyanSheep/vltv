import Link from "next/link";
import { UserRound } from "lucide-react";
import { readArchive } from "@/lib/api";
import { userHref } from "@/lib/account-links";
import { currentViewer, type UserProfile } from "@/lib/auth";

export const metadata = { title: "个人主页" };

export default async function UserPage({ params }: PageProps<"/users/[id]">) {
  const { id } = await params;
  const [profile, viewer] = await Promise.all([readArchive<UserProfile>(userHref(id)), currentViewer().catch(() => null)]);
  return <section className="panel account-panel" aria-labelledby="profile-title">
    <div className="community-actions user-heading">
      <UserRound size={24} aria-hidden="true" />
      <h1 id="profile-title" className="page-title">{profile.nickname}</h1>
      {viewer?.account_id === profile.account_id && <Link className="community-link" href="/account">编辑资料</Link>}
    </div>
    {profile.bio && <p className="community-text">{profile.bio}</p>}
    {profile.player_id && <Link className="community-link" href={`/players/${profile.player_id}`}>
      {profile.player_name ? `选手主页 · ${profile.player_name}` : "选手主页"}
    </Link>}
  </section>;
}
