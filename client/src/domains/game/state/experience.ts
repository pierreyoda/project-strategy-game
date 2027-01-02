import type { TierMeta } from "../session/protocol";
import type { ReplacementView } from "./combat";
import type { UnitView } from "./worldState";

/** How far one of the viewer's units is on its way up the tiers of experience. */
export type ExperienceView = {
  tier: TierMeta;
  /** The tier after its own, `null` for a unit in the last one. */
  next: TierMeta | null;
  /** What it has learned since its tier began, out of what takes it to the next: as much as it takes in the last one. */
  learned: number;
  asked: number;
  /** What having one of its companies replaced now would take away, `null` when none can be. */
  dilution: Dilution | null;
};

/** The points recruits cost a unit, and the tier it would be back to, `null` when it keeps its own. */
export type Dilution = { points: number; tier: TierMeta | null };

/** The tier so much experience is in, by what each starts from. */
const tierAt = (tiers: readonly TierMeta[], experience: number): TierMeta | null =>
  tiers.findLast(({ from }) => from <= experience) ?? null;

/** `null` in a scenario without experience. */
export const experienceOf = (
  tiers: readonly TierMeta[],
  { tier, experience }: Pick<UnitView, "tier" | "experience">,
  replacement: ReplacementView | null,
): ExperienceView | null => {
  if (!tier) {
    return null;
  }
  const next = tiers.find(({ from }) => from > tier.from) ?? null;
  const left = replacement?.refusal === null ? tierAt(tiers, replacement.experience) : null;
  return {
    tier,
    next,
    learned: next ? experience - tier.from : 1,
    asked: next ? next.from - tier.from : 1,
    dilution:
      replacement?.refusal === null
        ? { points: experience - replacement.experience, tier: left && left.from < tier.from ? left : null }
        : null,
  };
};
