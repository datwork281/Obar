"""Makes `places.txt`: the provinces and communes of Vietnam since July 2025, and the names from before that lead to them.

    python makeplaces.py full.json provinces-gis-part-*.ndjson address.json

`full.json` is `json/full_json_generated_data_vn_units.json` and the `ndjson` files are `elasticsearch/*` of
https://github.com/ThangLeQuoc/vietnamese-provinces-database, `address.json` is that of the npm package
`vietnam-address-database`. Both are MIT.
"""
import collections, json, math, pathlib, re, sys, unicodedata

# Where the forecast of a whole province is taken: the city it is named after or run from.
CENTRES = """Hà Nội=Hoàn Kiếm|Cao Bằng=Thục Phán|Tuyên Quang=Minh Xuân|Điện Biên=Điện Biên Phủ|Lai Châu=Tân Phong|Sơn La=Tô Hiệu
Lào Cai=Lào Cai|Thái Nguyên=Phan Đình Phùng|Lạng Sơn=Lương Văn Tri|Quảng Ninh=Hồng Gai|Bắc Ninh=Kinh Bắc|Phú Thọ=Việt Trì
Hải Phòng=Hồng Bàng|Hưng Yên=Phố Hiến|Ninh Bình=Hoa Lư|Thanh Hóa=Hạc Thành|Nghệ An=Trường Vinh|Hà Tĩnh=Thành Sen
Quảng Trị=Nam Đông Hà|Huế=Thuận Hóa|Đà Nẵng=Hải Châu|Quảng Ngãi=Cẩm Thành|Gia Lai=Pleiku|Khánh Hòa=Nha Trang
Đắk Lắk=Buôn Ma Thuột|Lâm Đồng=Xuân Hương - Đà Lạt|Đồng Nai=Trấn Biên|Hồ Chí Minh=Sài Gòn|Tây Ninh=Tân Ninh
Đồng Tháp=Cao Lãnh|Vĩnh Long=Long Châu|An Giang=Long Xuyên|Cần Thơ=Ninh Kiều|Cà Mau=An Xuyên"""
# The provinces that are gone, and the commune in which their city was.
GONE = """Hà Giang=Hà Giang 2|Yên Bái=Yên Bái|Bắc Kạn=Bắc Kạn|Vĩnh Phúc=Vĩnh Yên|Hòa Bình=Hòa Bình|Bắc Giang=Bắc Giang
Thái Bình=Thái Bình|Hải Dương=Hải Dương|Hà Nam=Phủ Lý|Nam Định=Nam Định|Quảng Bình=Đồng Hới|Quảng Nam=Tam Kỳ
Kon Tum=Kon Tum|Bình Định=Quy Nhơn|Phú Yên=Tuy Hòa|Ninh Thuận=Phan Rang|Bình Thuận=Phan Thiết|Đắk Nông=Bắc Gia Nghĩa
Bình Phước=Bình Phước|Bình Dương=Thủ Dầu Một|Bà Rịa - Vũng Tàu=Vũng Tàu|Long An=Long An|Tiền Giang=Mỹ Tho|Bến Tre=Bến Tre
Trà Vinh=Trà Vinh|Sóc Trăng=Sóc Trăng|Hậu Giang=Vị Thanh|Bạc Liêu=Bạc Liêu|Kiên Giang=Rạch Giá"""
UNIT = re.compile(r"^(Thành phố|Tỉnh|Quận|Huyện|Thị xã|Thị trấn|Phường|Xã|Đặc khu)\s+", re.I)


def table(s):
    return dict(x.split("=") for x in re.split(r"[|\n]", s))


def tidy(s):
    """One way to place the tone mark: `Hòa` and `Thủy`, not `Hoà` and `Thuỷ`."""
    s = re.sub(r"\s+", " ", unicodedata.normalize("NFC", s.replace("’", "'"))).strip()
    for a, b in zip("oà oá oả oã oạ oè oé oẻ oẽ oẹ".split(), "òa óa ỏa õa ọa òe óe ỏe õe ọe".split()):
        s = re.sub(a + r"(?!\w)", b, s)
    for a, b in zip("uỳ uý uỷ uỹ uỵ".split(), "ùy úy ủy ũy ụy".split()):
        s = re.sub(r"(?<![qQ])" + a + r"(?!\w)", b, s)
    return s


def bare(s):
    s = tidy(s)
    # `Quận 1` is known by the whole of its name.
    return s if re.fullmatch(r"\D+\d+", s) else UNIT.sub("", s)


def main(full, *rest):
    *parts, address = rest
    centre = {}
    for line in b"".join(pathlib.Path(p).read_bytes() for p in sorted(parts)).split(b"\n"):
        if b'"Wards"' in line[:4000]:
            for w in json.loads(line)["Wards"]:
                centre[w["Code"]] = (w["GIS"]["Center"]["lat"], w["GIS"]["Center"]["lon"])
    provinces = json.loads(pathlib.Path(full).read_text("utf8"))
    maps = next(t for t in json.loads(pathlib.Path(address).read_text("utf8")) if t.get("name") == "ward_mappings")["data"]
    by_name, old, lost = {}, collections.defaultdict(list), 0
    for p in provinces:
        for w in p["Wards"]:
            by_name[bare(p["Name"]), tidy(w["FullName"]).lower()] = by_name[bare(p["Name"]), bare(w["Name"]).lower()] = w["Code"]
    for m in maps:
        if not m["old_ward_name"]:
            continue
        p = bare(m["new_province_name"])
        # The codes of this table are wrong in places, the names are not.
        code = by_name.get((p, tidy(m["new_ward_name"]).lower())) or by_name.get((p, bare(m["new_ward_name"]).lower()))
        if code:
            old[code].append((bare(m["old_ward_name"]), bare(m["old_district_name"]), bare(m["old_province_name"])))
        else:
            lost += 1
    centres, gone, out, seen = table(CENTRES), table(GONE), [], set()
    for p in provinces:
        name = bare(p["Name"])
        wards = {bare(w["Name"]): w for w in p["Wards"]}
        at = centre[wards[centres.pop(name)]["Code"]]
        out.append(f"P\t{name}\t{at[0]:.4f}\t{at[1]:.4f}")
        districts = sorted({(o[1], o[2]) for w in p["Wards"] for o in old[w["Code"]]}, key=lambda d: (d[1], d[0]))
        out += [f"D\t{d}\t{o}" for d, o in districts]
        for n, w in wards.items():
            lat, lon = centre[w["Code"]]
            mine = old[w["Code"]]
            names = sorted({o[0] for o in mine if o[0] != n})
            where = sorted({districts.index((o[1], o[2])) for o in mine})
            # The old province whose city this was.
            city = next((g for g, c in gone.items() if c == n and any(o[2] == g for o in mine)), "")
            if city:
                gone.pop(city)
            out.append(f"W\t{n}\t{lat:.4f}\t{lon:.4f}\t{';'.join(names)}\t{';'.join(map(str, where))}\t{city}".rstrip("\t"))
    assert not centres and not gone, (centres, gone)
    pathlib.Path(__file__).with_name("places.txt").write_text("\n".join(out) + "\n", "utf8", newline="\n")
    print(len(provinces), "provinces,", sum(x[0] == "W" for x in out), "communes,", lost, "old names without a place")


if __name__ == "__main__":
    main(*sys.argv[1:])
