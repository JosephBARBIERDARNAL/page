import { describe, expect, it } from "bun:test";

import * as wasm from "../dist-bun/page_validation.js";
import { createApi, SafetyLimits, PageError, ValidationProfile } from "../src/api.js";

const { isPdfCompliantBytes, validatePdfBytes } = createApi(wasm);

function minimalPdf(withPage = false): Uint8Array {
  const objects = [
    "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
    "2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n",
  ];
  if (withPage) {
    objects[1] = "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n";
    objects.push(
      "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /PresSteps <<>> >>\nendobj\n",
    );
  }
  return buildPdf(objects);
}

function buildPdf(objects: string[], trailerEntries = ""): Uint8Array {
  let data = "%PDF-1.4\n";
  const offsets: number[] = [];
  for (const pdfObject of objects) {
    offsets.push(data.length);
    data += pdfObject;
  }
  const xrefOffset = data.length;
  data += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  data += offsets
    .map((offset) => `${offset.toString().padStart(10, "0")} 00000 n \n`)
    .join("");
  data += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R ${trailerEntries}>>\nstartxref\n${xrefOffset}\n%%EOF\n`;
  return new TextEncoder().encode(data);
}

function pdfWithDates(infoDate: string, xmpDate: string): Uint8Array {
  const xmp = `<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?><x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/"><xmp:CreateDate>${xmpDate}</xmp:CreateDate></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end="w"?>`;
  const objects = [
    "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Metadata 3 0 R >>\nendobj\n",
    "2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n",
    `3 0 obj\n<< /Type /Metadata /Subtype /XML /Length ${xmp.length} >>\nstream\n${xmp}\nendstream\nendobj\n`,
    `4 0 obj\n<< /CreationDate (${infoDate}) >>\nendobj\n`,
  ];
  return buildPdf(objects, "/Info 4 0 R ");
}

describe("page-validation", () => {
  it("resolves dates without a time zone in the JavaScript local zone", async () => {
    const previous = process.env.TZ;
    process.env.TZ = "Europe/Berlin";
    try {
      const datesMatch = async (infoDate: string) => {
        const report = await validatePdfBytes(
          pdfWithDates(infoDate, "2026-07-27T12:30:45"),
          { profile: ValidationProfile.PDF_A_1B },
        );
        return !report.failures.some(
          (failure) => failure.ruleId === "ISO 19005-1:2005:6.7.3:1",
        );
      };
      expect(await datesMatch("D:20260727103045Z")).toBe(true);
      expect(await datesMatch("D:20260727123045Z")).toBe(false);
    } finally {
      if (previous === undefined) delete process.env.TZ;
      else process.env.TZ = previous;
    }
  });

  it("reports page locations in the typed and JSON APIs", async () => {
    const report = await validatePdfBytes(minimalPdf(true), {
      profile: ValidationProfile.PDF_A_2B,
    });
    const failure = report.failures.find(
      (failure) => failure.ruleId === "ISO 19005-2:2011:6.10:2",
    );
    expect(failure?.locations).toEqual([
      { objectNumber: 3, generation: 0, pageNumbers: [1] },
    ]);
    const raw = report
      .toJSON()
      .failures.find((failure) => failure.rule_id === "ISO 19005-2:2011:6.10:2");
    expect(raw?.locations).toEqual([
      { object_number: 3, generation: 0, page_numbers: [1] },
    ]);
  });
  it("exposes only the camelCase API methods", () => {
    expect(Object.keys(createApi(wasm)).sort()).toEqual([
      "isPdfCompliantBytes",
      "validatePdfBytes",
    ]);
  });

  it("exposes the upstream safety-limit defaults", () => {
    const limits = new SafetyLimits();

    expect(limits.maxInputSize).toBe(256 * 1024 * 1024);
    expect(limits.maxObjectCount).toBe(1_000_000);
    expect(limits.maxReferenceDepth).toBe(256);
    expect(limits.maxFormInvocations).toBe(SafetyLimits.DEFAULT_MAX_FORM_INVOCATIONS);
    expect(limits.maxTableSpan).toBe(SafetyLimits.DEFAULT_MAX_TABLE_SPAN);
    expect(limits.maxTableGridRows).toBe(SafetyLimits.DEFAULT_MAX_TABLE_GRID_ROWS);
    expect(limits.maxTableGridColumns).toBe(
      SafetyLimits.DEFAULT_MAX_TABLE_GRID_COLUMNS,
    );
    expect(limits.maxTableGridCells).toBe(SafetyLimits.DEFAULT_MAX_TABLE_GRID_CELLS);
    expect(limits.maxUnicodeCmapMappings).toBe(
      SafetyLimits.DEFAULT_MAX_UNICODE_CMAP_MAPPINGS,
    );
  });

  it("serializes custom safety limits", () => {
    const limits = new SafetyLimits({
      maxFormInvocations: 44,
      maxTableSpan: 9,
      maxTableGridRows: 10,
      maxTableGridColumns: 11,
      maxTableGridCells: 12,
      maxUnicodeCmapMappings: 13,
    });

    expect(limits.toJSON()).toMatchObject({
      max_form_invocations: 44,
      max_table_span: 9,
      max_table_grid_rows: 10,
      max_table_grid_columns: 11,
      max_table_grid_cells: 12,
      max_unicode_cmap_mappings: 13,
    });
  });

  it("creates independent unlimited presets and serializes every field", () => {
    const limits = SafetyLimits.unlimited();
    expect(Object.keys(limits).sort()).toEqual(Object.keys(new SafetyLimits()).sort());
    expect(Object.values(limits).every((value) => value === Infinity)).toBe(true);
    expect(Object.values(limits.toJSON()).every((value) => value === "unlimited")).toBe(
      true,
    );
    expect(JSON.stringify(limits)).not.toContain("null");

    limits.maxInputSize = 1;
    expect(limits.toJSON().max_input_size).toBe(1);
    expect(SafetyLimits.unlimited().maxInputSize).toBe(Infinity);
  });

  it("validates unlimited and mixed limits through the built Wasm module", async () => {
    const bytes = minimalPdf();
    const limits = SafetyLimits.unlimited();
    const report = await validatePdfBytes(bytes, {
      profile: ValidationProfile.PDF_A_1B,
      limits,
    });
    expect(report.isCompliant).toBe(false);
    expect(report.toJSON()).not.toHaveProperty("document");
    await expect(
      isPdfCompliantBytes(bytes, { profile: ValidationProfile.PDF_A_1B, limits }),
    ).resolves.toBe(false);

    limits.maxInputSize = 1;
    await expect(
      validatePdfBytes(bytes, { profile: ValidationProfile.PDF_A_1B, limits }),
    ).rejects.toThrow("1-byte limit");
    await expect(
      isPdfCompliantBytes(bytes, { profile: ValidationProfile.PDF_A_1B, limits }),
    ).rejects.toThrow("1-byte limit");

    const partialReport = await validatePdfBytes(bytes, {
      profile: ValidationProfile.PDF_A_1B,
      limits: { maxInputSize: Infinity },
    });
    expect(partialReport.isCompliant).toBe(false);
  });

  it("rejects invalid limit values during construction and after mutation", () => {
    for (const value of [NaN, -Infinity, -1, 0.5, Number.MAX_SAFE_INTEGER + 1]) {
      expect(() => new SafetyLimits({ maxInputSize: value })).toThrow(RangeError);
      const limits = SafetyLimits.unlimited();
      limits.maxInputSize = value;
      expect(() => JSON.stringify(limits)).toThrow(RangeError);
    }
  });

  it("rejects invalid unlimited tokens at the Wasm boundary", () => {
    for (const value of ["Infinity", "disabled", -1, 0.5]) {
      expect(() =>
        wasm.validatePdfBytes(
          minimalPdf(),
          "1b",
          JSON.stringify({ max_input_size: value }),
        ),
      ).toThrow("invalid safety limits");
    }
  });

  it("returns a typed report for byte input", async () => {
    const report = await validatePdfBytes(minimalPdf(), {
      profile: ValidationProfile.PDF_A_1B,
    });

    expect(report.profile).toBe(ValidationProfile.PDF_A_1B);
    expect(report.isCompliant).toBe(false);
    expect(report.failures.length).toBeGreaterThan(0);
    expect(report.failures[0]?.ruleId).toBeTruthy();
    expect(report.rules.total).toBeGreaterThan(0);
    expect(report.rules.failed).toBeGreaterThan(0);
    expect(report).not.toHaveProperty("exitCode");
    expect(report).not.toHaveProperty("checks");

    const jsonReport = report.toJSON();
    expect(jsonReport).toMatchObject({
      profile: "1b",
      is_compliant: false,
      rules: report.rules,
      failures: report.failures.map(({ ruleId, message }) => ({
        rule_id: ruleId,
        message,
      })),
    });
    expect(jsonReport).not.toHaveProperty("checks");
    expect(jsonReport.failures[0]).toHaveProperty("category");
    expect(jsonReport.failures[0]).not.toHaveProperty("guidance");
    expect(report.failures[0]).not.toHaveProperty("guidance");
    expect(jsonReport.failures[0]).not.toHaveProperty("object_id");
    expect(report.failures).toEqual(
      jsonReport.failures.map((failure) => ({
        ruleId: failure.rule_id,
        message: failure.message,
        category: failure.category,
        locations: failure.locations.map((location) => ({
          objectNumber: location.object_number,
          generation: location.generation,
          pageNumbers: location.page_numbers,
        })),
      })),
    );
    expect(jsonReport).not.toHaveProperty("file");
    expect(jsonReport).not.toHaveProperty("compliant");
    expect(jsonReport).not.toHaveProperty("source");
    expect(jsonReport).not.toHaveProperty("document");
    expect(report).not.toHaveProperty("file");
    expect(report).not.toHaveProperty("compliant");
    expect(JSON.parse(report.toJson())).toEqual(jsonReport);
  });

  it("returns the lazy compliance result", async () => {
    await expect(
      isPdfCompliantBytes(minimalPdf(), { profile: ValidationProfile.PDF_A_1B }),
    ).resolves.toBe(false);
  });

  it("raises PageError for malformed input", async () => {
    const error = await validatePdfBytes(new TextEncoder().encode("not a PDF"), {
      profile: ValidationProfile.PDF_A_1B,
    }).then(
      () => null,
      (caught: unknown) => caught,
    );

    expect(error).toBeInstanceOf(PageError);
    expect(error).toMatchObject({
      name: "PageError",
      kind: "parser",
      ruleId: "PDF-PARSE-001",
    });
  });

  it("exposes resource and profile error kinds with rule IDs", async () => {
    await expect(
      validatePdfBytes(minimalPdf(), {
        profile: ValidationProfile.PDF_A_1B,
        limits: { maxInputSize: 1 },
      }),
    ).rejects.toMatchObject({
      kind: "safety_limit",
      ruleId: "RESOURCE-LIMIT-001",
    });

    await expect(
      validatePdfBytes(minimalPdf(), { profile: "invalid" as ValidationProfile }),
    ).rejects.toMatchObject({
      kind: "profile",
      ruleId: "PROFILE-001",
    });
  });

  it("preserves configuration errors before invoking WASM", async () => {
    let wasmCalls = 0;
    const api = createApi({
      defaultSafetyLimits: wasm.defaultSafetyLimits,
      validatePdfBytes: () => {
        wasmCalls += 1;
        return "";
      },
      isPdfCompliantBytes: () => {
        wasmCalls += 1;
        return false;
      },
    });
    const invalidLimits = { maxInputSize: -1 };

    await expect(
      api.validatePdfBytes(minimalPdf(), {
        profile: ValidationProfile.PDF_A_1B,
        limits: invalidLimits,
      }),
    ).rejects.toBeInstanceOf(RangeError);
    await expect(
      api.isPdfCompliantBytes(minimalPdf(), {
        profile: ValidationProfile.PDF_A_1B,
        limits: invalidLimits,
      }),
    ).rejects.toBeInstanceOf(RangeError);

    expect(wasmCalls).toBe(0);
  });
});
