// Small shared helpers used across App and the board module.

/** Extract a human message from an openapi-fetch error payload. */
export function msg(error: unknown): string {
  if (error && typeof error === "object" && "error" in error) {
    return String((error as { error: unknown }).error);
  }
  return "Something went wrong";
}

/** Two-letter initials from a name or email, for avatars. */
export function initialsOf(s: string): string {
  const parts = s
    .trim()
    .split(/[\s@._-]+/)
    .filter(Boolean);
  if (parts.length === 0) return "U";
  return (parts[0][0] + (parts[1]?.[0] ?? "")).toUpperCase();
}
