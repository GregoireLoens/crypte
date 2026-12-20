import { describe, expect, it, vi } from "vitest";
import { render, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import EntryEditor from "#lib/components/EntryEditor.svelte";
import EntryList from "#lib/components/EntryList.svelte";
import EntryDetail from "#lib/components/EntryDetail.svelte";
import SettingsView from "#lib/components/SettingsView.svelte";
import type { EntryDetails, EntryInfo, Settings, VaultStatus } from "#lib/types.ts";

const api = vi.hoisted(() => ({
  entryTotp: vi.fn(),
  passwordStrength: vi.fn().mockResolvedValue({ score: 2, bits: 45 }),
  vaultAudit: vi.fn(),
  settingsUpdate: vi.fn(),
  vaultRekey: vi.fn(),
  vaultRestoreBackup: vi.fn(),
  vaultBackupList: vi.fn().mockResolvedValue([]),
  vaultBackupCreate: vi.fn(),
  vaultBackupRestore: vi.fn(),
  vaultBackupDelete: vi.fn(),
  vaultExport: vi.fn(),
  vaultImport: vi.fn(),
  keyfileCheck: vi.fn(),
  keyfileGenerate: vi.fn(),
}));

const dialog = vi.hoisted(() => ({
  open: vi.fn(),
  save: vi.fn(),
}));

const clipboard = vi.hoisted(() => ({
  copyWithAutoClear: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("#lib/api.ts", () => api);
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: dialog.open,
  save: dialog.save,
}));
vi.mock("#lib/clipboard.ts", () => clipboard);

async function expectAccessible(container: HTMLElement) {
  const results = await axe.run(container, {
    rules: {
      // jsdom ne calcule pas les couleurs/contrastes réels.
      "color-contrast": { enabled: false },
    },
  });
  expect(
    results.violations.map(
      (v) =>
        `${v.id} (${v.impact}): ${v.help} — ${v.nodes
          .map((node) => node.target.join(", "))
          .join(" | ")}`,
    ),
  ).toEqual([]);
}

const entry: EntryInfo = {
  uuid: "11111111-1111-4111-8111-111111111111",
  title: "GitHub",
  username: "alice",
  url: "https://github.com",
  group: "Internet",
  tags: ["dev"],
  favorite: true,
  has_totp: true,
};

const details: EntryDetails = {
  info: entry,
  password: "s3cr3t!",
  notes: "Une note",
  custom_fields: [
    { name: "Compte", value: "perso", protected: false },
    { name: "PIN", value: "1234", protected: true },
  ],
  otp: "otpauth://totp/Crypte:alice?secret=GEZDGNBVGY3TQOJQ&period=30&digits=8",
  attachments: [{ name: "piece.txt", size: 200, protected: true }],
  history: [
    {
      index: 0,
      title: "GitHub v1",
      username: "alice",
      url: null,
      notes: null,
      tags: [],
      favorite: false,
    },
  ],
};

const settings: Settings = {
  clipboard_clear_seconds: 20,
  auto_lock_minutes: 5,
  clear_clipboard_on_lock: true,
};

const status: VaultStatus = {
  path: "/tmp/coffre.kdbx",
  dirty: false,
  keyfile: null,
  backup_available: true,
};

describe("accessibilité (axe-core)", () => {
  it("EntryEditor ne présente pas de violation", async () => {
    api.entryTotp.mockResolvedValue({
      code: "12345678",
      valid_for: 10,
      period: 30,
      digits: 8,
      issuer: "Crypte",
      label: "Crypte:alice",
    });
    const { container } = render(EntryEditor, {
      props: {
        title: "Nouvelle entrée",
        initial: { title: "" },
        onSave: vi.fn(),
        onClose: vi.fn(),
      },
    });
    await expectAccessible(container);
  });

  it("EntryList et EntryDetail ne présentent pas de violation", async () => {
    api.entryTotp.mockResolvedValue({
      code: "12345678",
      valid_for: 10,
      period: 30,
      digits: 8,
      issuer: "Crypte",
      label: "Crypte:alice",
    });
    const list = render(EntryList, {
      props: { entries: [entry], selected: entry.uuid, onselect: vi.fn() },
    });
    await expectAccessible(list.container);

    const detail = render(EntryDetail, {
      props: {
        details,
        onedit: vi.fn(),
        ondelete: vi.fn(),
        onfavorite: vi.fn(),
        onrestorehistory: vi.fn(),
        onattachmentadd: vi.fn(),
        onattachmentexport: vi.fn(),
        onattachmentremove: vi.fn(),
      },
    });
    await waitFor(() =>
      expect(detail.container.querySelector(".totp-code")).not.toBeNull(),
    );
    await expectAccessible(detail.container);
  });

  it("SettingsView ne présente pas de violation", async () => {
    const report = {
      total_entries: 1,
      weak: [
        {
          uuid: entry.uuid,
          title: "GitHub",
          username: "alice",
          group: "Internet",
          score: 1,
          length: 8,
        },
      ],
      reused: [],
      old: [],
      without_totp: 0,
    };
    const { container } = render(SettingsView, {
      props: {
        settings,
        vaultStatus: status,
        auditState: { status: "ready", report },
        onsettingsupdated: vi.fn(),
        onvaultchanged: vi.fn(),
        onlocknow: vi.fn(),
        onviewreview: vi.fn(),
        onauditretry: vi.fn(),
      },
    });
    await expectAccessible(container);
  });
});
