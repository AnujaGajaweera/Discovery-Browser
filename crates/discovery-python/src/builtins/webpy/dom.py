# webpy/dom.py
#
# Brython-style DOM abstraction layer.
# Wraps the Rust ServoNodeRef globals with Pythonic operators and properties.

from webpy.events import EventMixin


class ClassListProxy:
    """
    Brython-style class list.

    Supports:
        el.class_list += "active"    → classList.add("active")
        el.class_list -= "inactive"  → classList.remove("inactive")
        el.class_list ^= "toggled"   → classList.toggle("toggled")
        "active" in el.class_list    → classList.contains("active")
    """
    def __init__(self, element: "Element"):
        self._element = element

    def __iadd__(self, cls: str) -> "ClassListProxy":
        self._element._node.classList.add(cls)
        return self

    def __isub__(self, cls: str) -> "ClassListProxy":
        self._element._node.classList.remove(cls)
        return self

    def __ixor__(self, cls: str) -> "ClassListProxy":
        self._element._node.classList.toggle(cls)
        return self

    def __contains__(self, cls: str) -> bool:
        return self._element._node.classList.contains(cls)

    def add(self, *classes: str) -> None:
        for cls in classes:
            self._element._node.classList.add(cls)

    def remove(self, *classes: str) -> None:
        for cls in classes:
            self._element._node.classList.remove(cls)

    def toggle(self, cls: str) -> bool:
        return self._element._node.classList.toggle(cls)

    def contains(self, cls: str) -> bool:
        return self._element._node.classList.contains(cls)

    def __repr__(self) -> str:
        return f"ClassListProxy({self._element._node.className!r})"


class StyleProxy:
    """Dict-like access to element styles: el.style['color'] = 'red'."""
    def __init__(self, element: "Element"):
        self._element = element

    def __getitem__(self, prop: str) -> str:
        return self._element._node.style.getPropertyValue(prop)

    def __setitem__(self, prop: str, value: str) -> None:
        self._element._node.style.setProperty(prop, value)

    def __delitem__(self, prop: str) -> None:
        self._element._node.style.removeProperty(prop)


class Element(EventMixin):
    """
    Brython-style DOM element wrapper.

    Operators:
        parent <= child     append child
        parent >= child     prepend child
        parent - child      remove child
        el["attr"]          get attribute
        el["attr"] = val    set attribute
        del el["attr"]      remove attribute
    """

    def __init__(self, node):
        super().__init__(node)
        self._node = node
        self._class_list = ClassListProxy(self)
        self._style = StyleProxy(self)

    # ── Content ─────────────────────────────────────────────────────────────

    @property
    def text(self) -> str:
        return self._node.textContent

    @text.setter
    def text(self, value: str) -> None:
        self._node.textContent = str(value)

    @property
    def html(self) -> str:
        return self._node.innerHTML

    @html.setter
    def html(self, value: str) -> None:
        self._node.innerHTML = str(value)

    # ── Attributes ──────────────────────────────────────────────────────────

    def __getitem__(self, key: str) -> str:
        return self._node.getAttribute(key)

    def __setitem__(self, key: str, value: str) -> None:
        self._node.setAttribute(key, str(value))

    def __delitem__(self, key: str) -> None:
        self._node.removeAttribute(key)

    # ── Class list ──────────────────────────────────────────────────────────

    @property
    def class_list(self) -> ClassListProxy:
        return self._class_list

    @property
    def class_name(self) -> str:
        return self._node.className

    # ── Style ────────────────────────────────────────────────────────────────

    @property
    def style(self) -> StyleProxy:
        return self._style

    # ── Geometry ─────────────────────────────────────────────────────────────

    @property
    def width(self) -> float:
        return self._node.getBoundingClientRect().width

    @property
    def height(self) -> float:
        return self._node.getBoundingClientRect().height

    @property
    def x(self) -> float:
        return self._node.getBoundingClientRect().left

    @property
    def y(self) -> float:
        return self._node.getBoundingClientRect().top

    # ── Identity ─────────────────────────────────────────────────────────────

    @property
    def id(self) -> str:
        return self._node.id

    @property
    def tag(self) -> str:
        return self._node.tagName.lower()

    # ── Brython-style DOM operators ──────────────────────────────────────────

    def __le__(self, child: "Element") -> "Element":
        """parent <= child  →  parent.appendChild(child)"""
        self._node.appendChild(child._node)
        return self

    def __ge__(self, child: "Element") -> "Element":
        """parent >= child  →  parent.prepend(child)"""
        self._node.prepend(child._node)
        return self

    def __sub__(self, child: "Element") -> "Element":
        """parent - child  →  parent.removeChild(child)"""
        self._node.removeChild(child._node)
        return self

    # ── Manipulation ─────────────────────────────────────────────────────────

    def before(self, sibling: "Element") -> None:
        self._node.before(sibling._node)

    def after(self, sibling: "Element") -> None:
        self._node.after(sibling._node)

    def replace(self, new_el: "Element") -> None:
        self._node.replaceWith(new_el._node)

    def remove(self) -> None:
        self._node.remove()

    def clear(self) -> None:
        self._node.innerHTML = ""

    def clone(self, deep: bool = False) -> "Element":
        return Element(self._node.cloneNode(deep))

    # ── Value (forms) ─────────────────────────────────────────────────────────

    @property
    def value(self) -> str:
        return self._node.value

    @value.setter
    def value(self, v: str) -> None:
        self._node.value = str(v)

    def __repr__(self) -> str:
        return f"Element(<{self.tag} id={self.id!r}>)"


class NodeList:
    """Iterable list of Element wrappers returned by query_all()."""

    def __init__(self, nodes):
        self._nodes = [Element(n) for n in nodes]

    def __iter__(self):
        return iter(self._nodes)

    def __len__(self) -> int:
        return len(self._nodes)

    def __getitem__(self, idx: int) -> Element:
        return self._nodes[idx]

    def first(self) -> Element:
        if not self._nodes:
            raise IndexError("NodeList is empty")
        return self._nodes[0]

    def last(self) -> Element:
        if not self._nodes:
            raise IndexError("NodeList is empty")
        return self._nodes[-1]

    def __repr__(self) -> str:
        return f"NodeList({len(self._nodes)} elements)"


class DocumentProxy:
    """
    Brython-style document proxy.

    document["id"]               → Element by id
    document.query("css")        → first matching Element
    document.query_all("css")    → NodeList of all matches
    document.create("tag")       → new Element
    """

    def __init__(self, raw_doc):
        self._doc = raw_doc

    def __getitem__(self, element_id: str) -> Element:
        node = self._doc.getElementById(element_id)
        if node is None:
            raise KeyError(f"No element with id '{element_id}'")
        return Element(node)

    def query(self, selector: str) -> Element:
        node = self._doc.querySelector(selector)
        if node is None:
            raise ValueError(f"No element matching '{selector}'")
        return Element(node)

    def query_all(self, selector: str) -> NodeList:
        nodes = self._doc.querySelectorAll(selector)
        return NodeList(nodes)

    def create(self, tag: str) -> Element:
        return Element(self._doc.createElement(tag))

    @property
    def title(self) -> str:
        return self._doc.title

    @title.setter
    def title(self, value: str) -> None:
        self._doc.title = str(value)

    @property
    def body(self) -> Element:
        return Element(self._doc.body)

    @property
    def head(self) -> Element:
        return Element(self._doc.head)

    def __repr__(self) -> str:
        return f"Document(title={self.title!r})"
