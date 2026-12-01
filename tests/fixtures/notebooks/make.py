"""Regenerate the notebook fixtures. See README.md.

    uv run --with nbformat --with nbclient --with ipykernel --with matplotlib \
        --with pandas python make.py
"""
import base64, io, os, re, sys, tempfile
import nbformat
from nbformat import v4
from nbclient import NotebookClient

HERE = os.path.dirname(os.path.abspath(__file__))
KERNELSPEC = {"display_name": "Python 3 (ipykernel)", "language": "python", "name": "python3"}


def tiny_png():
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(figsize=(2, 1.2), dpi=50)
    ax.plot([0, 1, 2], [0, 1, 0])
    buf = io.BytesIO()
    fig.savefig(buf, format="png")
    return base64.b64encode(buf.getvalue()).decode()


def write(nb, name):
    nbformat.validate(nb)
    nbformat.write(nb, os.path.join(HERE, name))


def scrub(nb):
    home = os.path.expanduser("~")
    for c in nb.cells:
        if c.cell_type != "code":
            continue
        # first-run matplotlib font-cache chatter is machine noise
        c["outputs"] = [o for o in c.get("outputs", []) if not (
            o.output_type == "stream" and o.name == "stderr" and "font cache" in o.text)]
        for o in c.get("outputs", []):
            if o.output_type == "error":
                o.traceback = [t.replace(home, "~") for t in o.traceback]
                assert home not in "".join(o.traceback)


def basic():
    nb = v4.new_notebook(metadata={
        "kernelspec": KERNELSPEC,
        "custom_tool": {"keep": "me", "n": 1.5},
    })
    nb.cells = [
        v4.new_markdown_cell("# Basic notebook\n\nA café — naïve ✓ test with *emphasis*."),
        v4.new_code_cell("import math\nprint('café — naïve ✓', math.pi)"),
        v4.new_code_cell(
            "import matplotlib.pyplot as plt\n"
            "fig, ax = plt.subplots(figsize=(2, 1.2), dpi=50)\nax.plot([0, 1, 2], [0, 1, 0])\nplt.show()"),
        v4.new_code_cell(
            "import pandas as pd\npd.DataFrame({'a': [1, 2], 'b': ['x', 'y']})"),
        v4.new_code_cell("1 / 0", metadata={"tags": ["raises-exception"]}),
    ]
    for c in nb.cells:  # cell ids are random; make the fixture stable and readable
        pass
    with tempfile.TemporaryDirectory() as tmp:
        NotebookClient(nb, kernel_name="python3", resources={"metadata": {"path": tmp}},
                       record_timing=False).execute()
    # stable ids
    for i, c in enumerate(nb.cells):
        c["id"] = f"basic-{i}"
    scrub(nb)
    write(nb, "basic.ipynb")


def attachments():
    png = tiny_png()
    nb = v4.new_notebook(metadata={"kernelspec": KERNELSPEC,
                                   "language_info": {"name": "python"}})
    c = v4.new_markdown_cell("Here is a plot:\n\n![plot](attachment:plot.png)\n")
    c["attachments"] = {"plot.png": {"image/png": png}}
    c["id"] = "attachments-0"
    nb.cells = [c]
    write(nb, "attachments.ipynb")


def tags():
    nb = v4.new_notebook(metadata={"kernelspec": KERNELSPEC,
                                   "language_info": {"name": "python"}})

    def cell(src, out, tag, i, n):
        c = v4.new_code_cell(src, execution_count=n)
        c.outputs = [v4.new_output("stream", name="stdout", text=out)]
        if tag:
            c.metadata["tags"] = [tag]
        c["id"] = f"tags-{i}"
        return c

    nb.cells = [
        cell("x_plain = 1\nprint('OUT-PLAIN')", "OUT-PLAIN\n", None, 0, 1),
        cell("x_hide_cell = 1\nprint('OUT-HIDE-CELL')", "OUT-HIDE-CELL\n", "hide-cell", 1, 2),
        cell("x_hide_input = 1\nprint('OUT-HIDE-INPUT')", "OUT-HIDE-INPUT\n", "hide-input", 2, 3),
        cell("x_hide_output = 1\nprint('OUT-HIDE-OUTPUT')", "OUT-HIDE-OUTPUT\n", "hide-output", 3, 4),
        v4.new_raw_cell("RAW TEXT"),
    ]
    nb.cells[-1]["id"] = "tags-4"
    write(nb, "tags.ipynb")


def unsafe():
    nb = v4.new_notebook(metadata={"kernelspec": KERNELSPEC,
                                   "language_info": {"name": "python"}})
    html = [
        "<table><tr><td>1</td></tr></table><script>alert(1)</script>",
        "<img src=x onerror=alert(1)>",
        '<a href="javascript:alert(1)">x</a>',
        '<iframe src="https://example.com"></iframe>',
        "<style>body { display: none }</style><p>STYLE-TEXT</p>",
        '<form action="/x"><input name="q"><button>go</button></form>',
        '<object data="x.swf"></object><embed src="x.swf">',
        '<table class="dataframe"><tbody><tr><td>KEEP-ME</td></tr></tbody></table>',
        '<script>document.title = "pwned"</script>',
    ]
    svg = ('<svg xmlns="http://www.w3.org/2000/svg" width="100" height="60" onload="alert(1)">'
           '<script>alert(1)</script>'
           '<rect x="1" y="1" width="30" height="30" fill="red"/>'
           '<circle cx="60" cy="20" r="10"/>'
           '<path d="M 5 50 L 95 50"/>'
           '<text x="5" y="58">SVG-TEXT</text></svg>')
    cells = []
    for i, h in enumerate(html):
        c = v4.new_code_cell(f"display(HTML(...))  # case {i}", execution_count=i + 1)
        c.outputs = [v4.new_output("display_data", data={"text/html": h, "text/plain": "<IPython.core.display.HTML object>"})]
        c["id"] = f"unsafe-{i}"
        cells.append(c)
    c = v4.new_code_cell("display(SVG(...))  # svg", execution_count=len(html) + 1)
    c.outputs = [v4.new_output("display_data", data={"image/svg+xml": svg, "text/plain": "<IPython.core.display.SVG object>"})]
    c["id"] = f"unsafe-{len(html)}"
    cells.append(c)
    nb.cells = cells
    write(nb, "unsafe.ipynb")


if __name__ == "__main__":
    basic(); attachments(); tags(); unsafe()
