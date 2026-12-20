import { describe, expect, it } from "vitest";
import { render } from "@testing-library/svelte";
import Icon from "./Icon.svelte";

describe("Icon", () => {
  it("utilise la classe de remplissage du design system", () => {
    const { container } = render(Icon, {
      props: { name: "star", fill: true, class: "icon--sm" },
    });
    const icon = container.querySelector("span");
    expect(icon).toHaveClass("material-symbols-rounded", "icon", "icon--fill", "icon--sm");
    expect(icon).not.toHaveClass("ms-fill");
    expect(icon).toHaveAttribute("aria-hidden", "true");
    expect(icon).toHaveTextContent("star");
  });
});
