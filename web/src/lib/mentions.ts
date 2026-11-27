import type { SkillEntry } from "../store/types";

export interface MentionSegment {
  text: string;
  kind?: string;
  value?: string;
}

/** `ChatMention.kind` values: `@skill: <name>` tokens are "skill", paths "file" */
export type MentionKind = "skill" | "file";

/** One row of the `@` picker popup */
export interface MentionCandidate {
  /** The pinned `skill:` entry row (file mode only); selecting it rewrites the typed `@query` to `@skill:` */
  kind: "entry" | MentionKind;
  /** Inserted after the `@`: `skill:` (entry), `skill: <name>` (skill), relative path (file) */
  value: string;
  label: string;
  description?: string;
}

/** Skill-mode filter: what follows the `skill:` prefix of a picker query, null in file mode */
export function skillMentionQuery(query: string): string | null {
  return query.startsWith("skill:") ? query.slice("skill:".length) : null;
}

/** The pinned entry row shows while the typed query is a prefix of `skill:` (case-insensitive): `@`, `@s`, `@sk` … */
export function skillEntryVisible(query: string): boolean {
  return "skill:".startsWith(query.toLowerCase());
}

const SKILL_NAME_RE = /^[A-Za-z0-9_-]+$/;

/** Whether the `@skill:` grammar can express the name at all (mirrors the backend
 *  `agent::skill::is_mentionable_skill_name`): a hand-written SKILL.md may carry any
 *  non-empty name, and a token for one outside the charset would parse as a different skill. */
export function isMentionableSkillName(name: string): boolean {
  return SKILL_NAME_RE.test(name);
}

/** Whether the pinned `skill:` entry row leads anywhere: skills load lazily, so the row is
 *  offered until the list is known, then only while it holds a mentionable skill */
export function skillEntryAvailable(
  skills: SkillEntry[],
  loaded: boolean,
): boolean {
  return !loaded || skills.some((s) => isMentionableSkillName(s.name));
}

/** Skill candidates ranked: name prefix > name contains > description contains (case-insensitive,
 *  alphabetical within a tier — the backend sorts by name), capped; names the `@skill:`
 *  grammar cannot express are skipped */
export function rankSkills(
  skills: SkillEntry[],
  filter: string,
  cap: number,
): MentionCandidate[] {
  const q = filter.toLowerCase();
  const tier = (s: SkillEntry): number | null => {
    if (!q) return 0;
    const name = s.name.toLowerCase();
    if (name.startsWith(q)) return 0;
    if (name.includes(q)) return 1;
    return s.description.toLowerCase().includes(q) ? 2 : null;
  };
  return skills
    .filter((s) => isMentionableSkillName(s.name))
    .map((s, i) => ({ s, i, t: tier(s) }))
    .filter((x): x is { s: SkillEntry; i: number; t: number } => x.t !== null)
    .sort((a, b) => a.t - b.t || a.i - b.i)
    .slice(0, cap)
    .map(({ s }) => ({
      kind: "skill" as const,
      value: `skill: ${s.name}`,
      label: s.name,
      description: s.description || undefined,
    }));
}

// Same token rules as the backend (`agent::skill::parse_skill_mentions`)
const SKILL_MENTION_RE = /(^|\s)@skill:\s*([A-Za-z0-9_-]+)/g;

/** UTF-16 ranges of the `@skill: <name>` tokens in `text` (from the `@` through the name).
 *  Hand-typed tokens get the same display metadata as picker-inserted ones. */
export function skillMentionRanges(text: string): Array<{ start: number; end: number }> {
  const out: Array<{ start: number; end: number }> = [];
  for (const m of text.matchAll(SKILL_MENTION_RE)) {
    const lead = m[1].length;
    const start = (m.index ?? 0) + lead;
    out.push({ start, end: start + m[0].length - lead });
  }
  return out;
}

function utf16IndexOf(text: string, charOffset: number): number {
  let u16 = 0;
  let seen = 0;
  for (const ch of text) {
    if (seen === charOffset) return u16;
    u16 += ch.length;
    seen += 1;
  }
  return u16;
}

export function splitByMentions(
  text: string,
  mentions: Array<{ start: number; end: number; kind?: string }> | undefined,
): MentionSegment[] {
  const hits: Array<{ start: number; end: number; kind: string; value: string }> = [];
  for (const m of mentions ?? []) {
    const start = utf16IndexOf(text, m.start);
    const end = utf16IndexOf(text, m.end);
    if (end > start) {
      hits.push({ start, end, kind: m.kind ?? "file", value: text.slice(start, end) });
    }
  }
  hits.sort((a, b) => a.start - b.start);

  const segments: MentionSegment[] = [];
  let last = 0;
  for (const h of hits) {
    if (h.start > last) {
      segments.push({ text: text.slice(last, h.start) });
    }
    segments.push({ text: text.slice(h.start, h.end), kind: h.kind, value: h.value });
    last = h.end;
  }
  if (last < text.length) {
    segments.push({ text: text.slice(last) });
  }
  return segments;
}

export function mentionDisplayPath(token: string, workDir: string): string {
  if (!workDir) return token;
  const wd = workDir.replace(/[\\/]+$/, "").replace(/\\/g, "/").toLowerCase();
  if (!wd) return token;
  const p = token.replace(/\\/g, "/");
  if (!p.toLowerCase().startsWith(`${wd}/`)) return token;
  return p.slice(wd.length + 1);
}
