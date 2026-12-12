import type { Message } from "../../crate-genotype-macro/tests/schema/message.type";

const message: Message = { sender: { name: "Ada" }, text: "hi" };
// @ts-expect-error The nested imported schema must not degrade to any.
message.sender.name = 42;
