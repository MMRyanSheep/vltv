export const userHref = (id: string) => `/users/${encodeURIComponent(id)}`;

export function safeReturn(value: string) {
  const origin = "https://vltv.local";
  if (!value.startsWith("/") || /[\\\x00-\x20\x7f]/.test(value)) return "/account";
  try {
    const url = new URL(value, origin);
    if (url.origin === origin && !url.pathname.startsWith("//") && !["/login", "/register"].includes(url.pathname)) {
      return `${url.pathname}${url.search}${url.hash}`;
    }
  } catch {
    return "/account";
  }
  return "/account";
}

export const loginHref = (destination: string) => `/login?${new URLSearchParams({ next: destination })}`;
