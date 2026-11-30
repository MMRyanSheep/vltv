import Link from "next/link";

export default function AdminForbidden() {
  return <section className="panel account-panel">
    <h1 className="page-title">需要管理员权限</h1>
    <Link className="community-link" href="/">返回战绩站</Link>
  </section>;
}
