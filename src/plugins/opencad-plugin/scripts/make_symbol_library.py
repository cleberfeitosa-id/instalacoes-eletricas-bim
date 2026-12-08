#!/usr/bin/env python3
"""Gera a biblioteca de blocos elétricos do plugin (assets/simbolos-eletricos.dxf).

Uso: python3 scripts/make_symbol_library.py

Os blocos têm atributos (CIRCUITO, POTENCIA, DESCRICAO) para preenchimento
manual no editor ou por automação; o plugin desenha as etiquetas de dados ao
lado do símbolo quando o bloco não expõe atributos. Unidades: milímetros.
"""
from __future__ import annotations

import math
import pathlib

import ezdxf

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "simbolos-eletricos.dxf"


def attr(block, tag: str, insert, height=90.0, default: str = "") -> None:
    attdef = block.add_attdef(
        tag,
        insert,
        height=height,
        dxfattribs={"layer": "0"},
    )
    attdef.dxf.text = default or tag


def add_common_attrs(block) -> None:
    attr(block, "CIRCUITO", (0, -420), default="C1")
    attr(block, "POTENCIA", (0, -540), default="0 W")
    attr(block, "DESCRICAO", (0, -660), default="")


def luminaria(doc):
    b = doc.blocks.new("LUMINARIA_LED")
    b.add_circle((0, 0), 150, dxfattribs={"layer": "EL-Luminarias"})
    b.add_line((-150, -150), (150, 150), dxfattribs={"layer": "EL-Luminarias"})
    b.add_line((-150, 150), (150, -150), dxfattribs={"layer": "EL-Luminarias"})
    add_common_attrs(b)


def tomada(doc):
    b = doc.blocks.new("TOMADA_2PT")
    b.add_circle((0, 0), 150, dxfattribs={"layer": "EL-Tomadas"})
    b.add_line((-80, 50), (80, 50), dxfattribs={"layer": "EL-Tomadas"})
    b.add_line((-80, -50), (80, -50), dxfattribs={"layer": "EL-Tomadas"})
    add_common_attrs(b)


def interruptor(doc):
    for name, stems in (("INTERRUPTOR_SIMPLES", 1), ("INTERRUPTOR_3WAY", 2)):
        b = doc.blocks.new(name)
        b.add_circle((0, 0), 80, dxfattribs={"layer": "EL-Interruptor"})
        b.add_line((80, 0), (260, 200), dxfattribs={"layer": "EL-Interruptor"})
        b.add_circle((260, 200), 35, dxfattribs={"layer": "EL-Interruptor"})
        if stems == 2:
            b.add_line((80, -100), (240, -60), dxfattribs={"layer": "EL-Interruptor"})
            b.add_circle((240, -60), 35, dxfattribs={"layer": "EL-Interruptor"})
        add_common_attrs(b)


def tue(doc):
    b = doc.blocks.new("TUE_EQUIPAMENTO")
    b.add_lwpolyline(
        [(-150, -150), (150, -150), (150, 150), (-150, 150), (-150, -150)],
        dxfattribs={"layer": "EL-Equipamentos"},
    )
    b.add_text(
        "M",
        height=120,
        dxfattribs={"layer": "EL-Equipamentos", "insert": (-55, -40)},
    )
    add_common_attrs(b)


def quadro(doc):
    b = doc.blocks.new("QUADRO_DISTRIBUICAO")
    b.add_lwpolyline(
        [(-600, -400), (600, -400), (600, 400), (-600, 400), (-600, -400)],
        dxfattribs={"layer": "EL-Quadros"},
    )
    b.add_line((0, -400), (0, 400), dxfattribs={"layer": "EL-Quadros"})
    add_common_attrs(b)


def disjuntor(doc):
    b = doc.blocks.new("DISJUNTOR")
    b.add_lwpolyline(
        [(-125, -75), (125, -75), (125, 75), (-125, 75), (-125, -75)],
        dxfattribs={"layer": "EL-Protecoes"},
    )
    b.add_line((-100, -50), (60, 50), dxfattribs={"layer": "EL-Protecoes"})
    add_common_attrs(b)


def dr(doc):
    b = doc.blocks.new("DR_2P")
    b.add_lwpolyline(
        [(-125, -75), (125, -75), (125, 75), (-125, 75), (-125, -75)],
        dxfattribs={"layer": "EL-Protecoes"},
    )
    b.add_text(
        "DR",
        height=70,
        dxfattribs={"layer": "EL-Protecoes", "insert": (-95, -30)},
    )
    b.add_circle((190, 0), 40, dxfattribs={"layer": "EL-Protecoes"})
    add_common_attrs(b)


def dps(doc):
    b = doc.blocks.new("DPS_T2")
    b.add_lwpolyline(
        [(-125, -75), (125, -75), (125, 75), (-125, 75), (-125, -75)],
        dxfattribs={"layer": "EL-Protecoes"},
    )
    b.add_line((-80, 50), (0, -50), dxfattribs={"layer": "EL-Protecoes"})
    b.add_line((0, -50), (80, 50), dxfattribs={"layer": "EL-Protecoes"})
    b.add_line((40, 50), (40, 90), dxfattribs={"layer": "EL-Protecoes"})
    add_common_attrs(b)


def caixa(doc):
    b = doc.blocks.new("CAIXA_PASSAGEM")
    b.add_lwpolyline(
        [(-100, -100), (100, -100), (100, 100), (-100, 100), (-100, -100)],
        dxfattribs={"layer": "EL-Caixas"},
    )
    b.add_circle((0, 0), 45, dxfattribs={"layer": "EL-Caixas"})
    add_common_attrs(b)


def main() -> None:
    doc = ezdxf.new("R2013", setup=True)
    doc.units = ezdxf.units.MM
    for layer, color in (
        ("EL-Luminarias", 2),
        ("EL-Tomadas", 3),
        ("EL-Interruptor", 4),
        ("EL-Equipamentos", 5),
        ("EL-Quadros", 6),
        ("EL-Protecoes", 1),
        ("EL-Caixas", 7),
    ):
        doc.layers.add(layer, color=color)

    luminaria(doc)
    tomada(doc)
    interruptor(doc)
    tue(doc)
    quadro(doc)
    disjuntor(doc)
    dr(doc)
    dps(doc)
    caixa(doc)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    doc.saveas(OUT)
    names = sorted(block.name for block in doc.blocks if not block.name.startswith("*"))
    print(f"{OUT} — {len(names)} blocos: {', '.join(names)}")


if __name__ == "__main__":
    main()
