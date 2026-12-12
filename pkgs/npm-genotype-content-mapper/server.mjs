import { runContentMapper } from "ts-content-mapper";
import mapper from "./wasm/mapper.js";

runContentMapper({
  diagnosticSource: "genotype",
  positionEncoding: "utf-8",
  transform({ fileName, content }) {
    return mapper.transform(fileName, content);
  },
});
