import { RESOURCES, RESOURCE_NAMES } from "../../resources";
import type { TechnologyMeta } from "../../session/protocol";
import { type Templates, gainsOf } from "./technologyText";

/** The words of a text, without their accents nor their capitals: "+5% taxes" is "5" and "taxes". */
const wordsOf = (text: string): string[] =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter((word) => word !== "");

/** What a technology is found by: its name, what its card says it brings, and the resources shown there as icons. */
const wordsFor = (templates: Templates, technology: TechnologyMeta): string[] => {
  const gains = gainsOf(templates, technology);
  const resources = RESOURCES.filter((resource) =>
    gains.some(({ figures }) => figures.some(({ icon }) => icon === resource)),
  );
  return [
    technology.name,
    ...gains.map(({ short }) => short),
    ...resources.map((resource) => RESOURCE_NAMES[resource]),
  ].flatMap(wordsOf);
};

/**
 * The technologies a search finds, by their IDs, those of the first tiers first: each word of it starts one of theirs.
 * None for a search without any word.
 */
export const findTechnologies = (
  templates: Templates,
  technologies: readonly TechnologyMeta[],
  query: string,
): string[] => {
  const sought = wordsOf(query);
  return sought.length === 0
    ? []
    : technologies
        .filter((technology) => {
          const words = wordsFor(templates, technology);
          return sought.every((start) => words.some((word) => word.startsWith(start)));
        })
        .sort((one, other) => one.tier - other.tier)
        .map(({ id }) => id);
};
