#!/usr/bin/env python3
"""Macht dieselben Bilder wie bilder.py auf Englisch, unter docs/en/bilder.

Es gibt nur ein Drehbuch: bilder.py. Hier werden darin vor dem Start alle
Texte ausgetauscht, die der Oberfläche über deren eigene Wörterbücher, die der
Beispiele über die Liste unten. Was fehlt, nennt es und hört auf.

Braucht dasselbe wie bilder.py und nimmt dieselben Namen einzelner Bilder.
"""
import ast, re, sys, types
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATES = HERE.parent / "crates"
GERMAN = re.compile(r"[äöüÄÖÜß„]|\b(der|die|das|dem|den|ein|eine|einen|kein|nicht|ist|wird|und|oder|mit|von|zu|nach|auf|aus|im|es|für|uns|wir|noch|Neu)\b")


def words():
    out = {}
    for de, en in re.findall(r"^  '((?:[^'\\]|\\.)*)': '((?:[^'\\]|\\.)*)',$", (CRATES / "pinboard-web/assets/en.js").read_text(), re.M):
        out[de.replace("\\'", "'")] = en.replace("\\'", "'")
    for line in (CRATES / "pinboard-core/src/en.txt").read_text().splitlines():
        if "\t" in line: out.setdefault(*line.split("\t"))
    for line in (HERE / "bilder_en.txt").read_text().splitlines():
        if "\t" in line: de, en = line.split("\t"); out[de.replace("\\n", "\n")] = en.replace("\\n", "\n")
    return out


WORDS, missing = words(), []


def say(text):
    if text in WORDS: return WORDS[text]
    part = lambda m: m[1] + WORDS.get(m[2], m[2]) + m[3]
    new = re.sub(r"(')([^']+)(')", part, text)
    new = re.sub(r"((?:^|>> )text=)([^'\"]+)()$", part, new)
    new = re.sub(r"(\[aria-label=)([^'\"\]]+)(\])", part, new)
    if new == text and GERMAN.search(text): missing.append(text)
    return new


class English(ast.NodeTransformer):
    def visit_Constant(self, node):
        return ast.copy_location(ast.Constant(say(node.value)), node) if isinstance(node.value, str) else node

    def visit_Call(self, node):
        # Was auf dem Bildschirm des Rechners steht, bleibt.
        return node if getattr(node.func, "id", "") == "print" else self.generic_visit(node)

    def visit_Assert(self, node):
        node.test = self.visit(node.test)
        return node

    def block(self, node):
        if ast.get_docstring(node, clean=False) is not None: node.body = node.body[1:] or [ast.Pass()]
        return self.generic_visit(node)

    visit_Module = visit_FunctionDef = visit_ClassDef = block


def load(name):
    module = types.ModuleType(name)
    module.__file__ = str(HERE / f"{name}.py")
    tree = ast.fix_missing_locations(English().visit(ast.parse((HERE / f"{name}.py").read_text())))
    return module, compile(tree, module.__file__, "exec")


if __name__ == "__main__":
    sys.path.insert(0, str(HERE))
    helper, code = load("nachbau")
    script, main = load("bilder")
    if missing: sys.exit("Ohne Englisch in bilder_en.txt:\n" + "\n".join(t.replace("\n", "\\n") for t in dict.fromkeys(missing)))
    exec(code, helper.__dict__)
    sys.modules["nachbau"] = helper
    exec(main, script.__dict__)
    script.OUT = HERE.parent / "docs/en/bilder"
    script.main()
