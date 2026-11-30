import { redirect } from "next/navigation";
import { CredentialsForm } from "@/components/account-forms";
import { safeReturn } from "@/lib/account-links";
import { currentViewer } from "@/lib/auth";

export const metadata = { title: "注册" };

export default async function RegisterPage({ searchParams }: PageProps<"/register">) {
  const { next } = await searchParams;
  const destination = safeReturn(typeof next === "string" ? next : "");
  if (await currentViewer()) redirect(destination);
  return <CredentialsForm mode="register" destination={destination} />;
}
