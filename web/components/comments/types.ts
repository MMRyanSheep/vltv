export type CommentTarget = { kind: "series" | "match" | "player" | "team"; id: string };

export type CommentPage = {
  comments: { comment_id: string; author_id: string; nickname: string; body: string; created_at: string }[];
  next: string | null;
};
