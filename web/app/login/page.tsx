import { redirect } from "next/navigation";
import { CredentialsForm } from "@/components/account-forms";
import { safeReturn } from "@/lib/account-links";
import { currentViewer } from "@/lib/auth";

export const metadata = { title: "登录" };

export default async function LoginPage({ searchParams }: PageProps<"/login">) {
  const { next } = await searchParams;
  const destination = safeReturn(typeof next === "string" ? next : "");
  if (await currentViewer()) redirect(destination);
  return <CredentialsForm mode="login" destination={destination} />;
}
