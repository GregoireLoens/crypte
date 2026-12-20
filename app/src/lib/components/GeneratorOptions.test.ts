import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/svelte";
import GeneratorOptions from "./GeneratorOptions.svelte";
import {
  DEFAULT_PASSWORD_OPTIONS,
  defaultPasswordOptions,
  estimateEntropy,
  hasCharacterSet,
  passwordPoolSize,
} from "#lib/generator.ts";

describe("GeneratorOptions", () => {
  it("fournit des défauts indépendants et une estimation théorique", () => {
    const first = defaultPasswordOptions();
    const second = defaultPasswordOptions();
    first.length = 32;
    expect(second.length).toBe(20);
    expect(DEFAULT_PASSWORD_OPTIONS.length).toBe(20);
    expect(passwordPoolSize(second)).toBe(80);
    expect(estimateEntropy(second)).toBe(126);
    expect(hasCharacterSet(second)).toBe(true);
  });

  it("partage les bornes, les labels et des IDs uniques", () => {
    render(GeneratorOptions, {
      props: { options: defaultPasswordOptions(), showLower: false },
    });
    render(GeneratorOptions, { props: { options: defaultPasswordOptions() } });

    const sliders = screen.getAllByLabelText("Longueur");
    expect(sliders).toHaveLength(2);
    expect(sliders[0].id).not.toBe(sliders[1].id);
    expect(sliders[0]).toHaveAttribute("min", "8");
    expect(sliders[0]).toHaveAttribute("max", "64");
    expect(screen.getAllByText(/Entre 8 et 64 caractères/)).toHaveLength(2);
    expect(sliders[0]).toHaveAttribute("aria-valuetext", "20 caractères");
    expect(screen.getAllByText("Majuscules").length).toBeGreaterThan(0);
    expect(screen.getByText("Minuscules")).toBeInTheDocument();
  });

  it("signale l’absence de jeu de caractères", () => {
    const options = {
      ...defaultPasswordOptions(),
      lower: false,
      upper: false,
      digits: false,
      symbols: false,
    };
    render(GeneratorOptions, { props: { options } });
    expect(screen.getByRole("alert")).toHaveTextContent(
      /au moins un jeu de caractères/,
    );
    expect(hasCharacterSet(options)).toBe(false);
  });
});
