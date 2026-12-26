// Country grouping for the VPN profile picker. Pure, no DOM. The
// backend decides each profile's country (src-tauri/src/vpn_profiles.rs)
// so the picker and privacy isolation always agree.

export interface CountryProfile {
  id: string;
  /** ISO 3166-1 alpha-2; null = the profile name does not say. */
  country: string | null;
  needsReimport: boolean;
}

export interface CountryGroup<P> {
  /** Country code, or "" for profiles whose country is unknown. */
  code: string;
  label: string;
  profiles: P[];
}

export function countryName(code: string, language: string): string {
  try {
    return new Intl.DisplayNames([language], { type: "region" }).of(code) ?? code;
  } catch {
    return code;
  }
}

/** Known countries by display name, unknown last; import order is
 *  kept inside each group. */
export function groupByCountry<P extends CountryProfile>(
  profiles: P[],
  language: string,
  unknownLabel: string,
): CountryGroup<P>[] {
  const groups = new Map<string, P[]>();
  for (const profile of profiles) {
    const code = profile.country ?? "";
    const list = groups.get(code);
    if (list) list.push(profile);
    else groups.set(code, [profile]);
  }
  return [...groups]
    .map(([code, list]) => ({
      code,
      label: code ? countryName(code, language) : unknownLabel,
      profiles: list,
    }))
    .sort((a, b) =>
      !a.code ? 1 : !b.code ? -1 : a.label.localeCompare(b.label, language));
}

/** Next usable server in the same group as the selected one,
 *  wrapping around; null when there is no other. */
export function nextServer<P extends CountryProfile>(
  profiles: P[],
  selectedId: string | null,
): P | null {
  const current = profiles.find((p) => p.id === selectedId);
  if (!current) return null;
  const same = profiles.filter((p) => p.country === current.country);
  const start = same.indexOf(current);
  for (let step = 1; step < same.length; step++) {
    const candidate = same[(start + step) % same.length];
    if (!candidate.needsReimport) return candidate;
  }
  return null;
}
