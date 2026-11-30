import type { Metadata } from "next";
import { Shell } from "@/components/shell";
import { currentViewer } from "@/lib/auth";
import "./globals.css";
import "./community.css";

export const metadata: Metadata = {
  title: { default: "VLTV 战绩档案", template: "%s | VLTV 战绩档案" },
  description: "基于本地无畏契约回放的比赛记录与选手统计。",
};

export default async function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  const viewer = await currentViewer().catch(() => null);
  return (
    <html lang="zh-CN">
      <body><Shell viewer={viewer ? { account_id: viewer.account_id, is_admin: viewer.is_admin } : null}>{children}</Shell></body>
    </html>
  );
}
