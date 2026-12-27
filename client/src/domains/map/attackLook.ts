/** How favourable odds are, for whatever shows them to be coloured alike. */
export type OddsTone = "success" | "warning" | "danger";

export const oddsTone = (odds: number): OddsTone => (odds > 0 ? "success" : odds === 0 ? "warning" : "danger");

const signed = new Intl.NumberFormat("en", { signDisplay: "exceptZero" });
/** With a minus sign rather than a hyphen, as every change is. */
export const oddsText = (odds: number): string => signed.format(odds).replace("-", "−");
