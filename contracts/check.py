#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Check v1 wire envelopes and resource identities; never execute an engine."""
import argparse
import base64
import hashlib
import json
import math
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parent
LIMITS = {'request_bytes': 8388608, 'json_depth': 32, 'source_bytes': 65536,
          'tree_nodes': 100000, 'tree_depth': 128, 'font_count': 16,
          'font_bytes': 4194304, 'total_font_bytes': 4194304,
          'response_bytes': 8388608, 'glyphs': 100000, 'batch_items': 1024}


class Invalid(ValueError):
    def __init__(self, code, path, message):
        self.code, self.path = code, path
        super().__init__(message)


def fail(code, path, message):
    raise Invalid(code, path, message)


def object_pairs(pairs):
    value = {}
    for key, item in pairs:
        if key in value:
            fail('INVALID_JSON', '', 'duplicate object key')
        value[key] = item
    return value


def decode(raw, byte_limit):
    if len(raw) > byte_limit:
        fail('RESOURCE_LIMIT', '', 'message byte limit exceeded')
    try:
        text = raw.decode('utf-8', errors='strict')
    except UnicodeDecodeError:
        fail('INVALID_UTF8', '', 'message is not UTF-8')
    # Bound nesting before json.loads allocates nested containers.
    depth, quoted, escaped = 0, False, False
    for ch in text:
        if quoted:
            if escaped:
                escaped = False
            elif ch == '\\':
                escaped = True
            elif ch == '"':
                quoted = False
        elif ch == '"':
            quoted = True
        elif ch in '[{':
            depth += 1
            if depth > LIMITS['json_depth']:
                fail('RESOURCE_LIMIT', '', 'JSON depth limit exceeded')
        elif ch in ']}':
            depth -= 1
    try:
        value = json.loads(text, object_pairs_hook=object_pairs,
                           parse_constant=lambda _: fail('INVALID_JSON', '', 'nonfinite JSON number'))
    except (json.JSONDecodeError, RecursionError, ValueError) as exc:
        if isinstance(exc, Invalid):
            raise
        fail('INVALID_JSON', '', 'malformed JSON')
    stack = [value]
    while stack:
        item = stack.pop()
        if isinstance(item, dict):
            stack.extend(item.keys())
            stack.extend(item.values())
        elif isinstance(item, list):
            stack.extend(item)
        elif isinstance(item, str):
            try:
                item.encode('utf-8', errors='strict')
            except UnicodeEncodeError:
                fail('INVALID_UTF8', '', 'unpaired Unicode surrogate')
        elif isinstance(item, float) and not math.isfinite(item):
            fail('INVALID_JSON', '', 'nonfinite JSON number')
    return value


def matches(value, schema, root, path=''):
    """The JSON Schema subset used in the two shipped envelope schemas."""
    if '$ref' in schema:
        target = root
        for part in schema['$ref'].removeprefix('#/').split('/'):
            target = target[part]
        return matches(value, target, root, path)
    if 'oneOf' in schema:
        count = 0
        for candidate in schema['oneOf']:
            try:
                matches(value, candidate, root, path)
                count += 1
            except Invalid:
                pass
        if count != 1:
            fail('INVALID_REQUEST', path, 'expected exactly one envelope shape')
        return
    types = {'object': lambda x: isinstance(x, dict),
             'array': lambda x: isinstance(x, list),
             'string': lambda x: isinstance(x, str),
             'integer': lambda x: type(x) is int,
             'number': lambda x: (type(x) is int and -sys.float_info.max <= x <= sys.float_info.max) or (type(x) is float and math.isfinite(x)),
             'boolean': lambda x: type(x) is bool, 'null': lambda x: x is None}
    if 'type' in schema and not types[schema['type']](value):
        fail('INVALID_REQUEST', path, 'wrong JSON type')
    if 'const' in schema and (type(value) is not type(schema['const']) or value != schema['const']):
        fail('INVALID_REQUEST', path, 'unexpected constant')
    if 'enum' in schema and value not in schema['enum']:
        fail('INVALID_REQUEST', path, 'unknown value')
    if isinstance(value, dict):
        props = schema.get('properties', {})
        if any(key not in value for key in schema.get('required', [])):
            fail('INVALID_REQUEST', path, 'missing required field')
        if schema.get('additionalProperties') is False and set(value) - set(props):
            fail('INVALID_REQUEST', path, 'unknown field')
        for key, item in value.items():
            if key in props:
                matches(item, props[key], root, path + '/' + key)
    if isinstance(value, list):
        if len(value) < schema.get('minItems', 0) or len(value) > schema.get('maxItems', sys.maxsize):
            fail('INVALID_REQUEST', path, 'array length outside bounds')
        for i, item in enumerate(value):
            if 'items' in schema:
                matches(item, schema['items'], root, path + '/' + str(i))
    if isinstance(value, str):
        if len(value) < schema.get('minLength', 0) or len(value) > schema.get('maxLength', sys.maxsize):
            fail('INVALID_REQUEST', path, 'string length outside bounds')
        if 'pattern' in schema and re.fullmatch(schema['pattern'], value) is None:
            fail('INVALID_REQUEST', path, 'string pattern mismatch')
    if type(value) in (float, int):
        if value < schema.get('minimum', -math.inf) or value > schema.get('maximum', math.inf):
            fail('INVALID_REQUEST', path, 'number outside bounds')
        if 'exclusiveMinimum' in schema and value <= schema['exclusiveMinimum']:
            fail('INVALID_REQUEST', path, 'number outside bounds')


def formula_contract_pin(identity, path, pins):
    """The engine accepts exactly its pinned formula contract (UNSUPPORTED_CONTRACT)."""
    pin = pins['formula'] or {}
    fields = ('origin', 'revision', 'schema_path', 'sha256')
    if any(identity.get(key) != pin.get(key) for key in fields):
        fail('UNSUPPORTED_CONTRACT', path, 'the formula contract is not the pinned one')


DESIGN_CONSTANTS = {'math_leading', 'axis_height', 'accent_base_height',
    'flattened_accent_base_height', 'subscript_shift_down', 'subscript_top_max',
    'subscript_baseline_drop_min', 'superscript_shift_up', 'superscript_shift_up_cramped',
    'superscript_bottom_min', 'superscript_baseline_drop_max', 'sub_superscript_gap_min',
    'superscript_bottom_max_with_subscript', 'space_after_script', 'upper_limit_gap_min',
    'upper_limit_baseline_rise_min', 'lower_limit_gap_min', 'lower_limit_baseline_drop_min',
    'stack_top_shift_up', 'stack_top_display_style_shift_up', 'stack_bottom_shift_down',
    'stack_bottom_display_style_shift_down', 'stack_gap_min', 'stack_display_style_gap_min',
    'stretch_stack_top_shift_up', 'stretch_stack_bottom_shift_down', 'stretch_stack_gap_above_min',
    'stretch_stack_gap_below_min', 'fraction_numerator_shift_up',
    'fraction_numerator_display_style_shift_up', 'fraction_denominator_shift_down',
    'fraction_denominator_display_style_shift_down', 'fraction_numerator_gap_min',
    'fraction_num_display_style_gap_min', 'fraction_rule_thickness', 'fraction_denominator_gap_min',
    'fraction_denom_display_style_gap_min', 'skewed_fraction_horizontal_gap',
    'skewed_fraction_vertical_gap', 'overbar_vertical_gap', 'overbar_rule_thickness',
    'overbar_extra_ascender', 'underbar_vertical_gap', 'underbar_rule_thickness',
    'underbar_extra_descender', 'radical_vertical_gap', 'radical_display_style_vertical_gap',
    'radical_rule_thickness', 'radical_extra_ascender', 'radical_kern_before_degree',
    'radical_kern_after_degree'}


def design_number(value, path, low, high, exclusive_low=False):
    if type(value) not in (int, float) or isinstance(value, bool) or not math.isfinite(value):
        fail('INVALID_REQUEST', path, 'design value must be a finite number')
    if value < low or value > high or (exclusive_low and value == low):
        fail('INVALID_REQUEST', path, 'design value outside bounds')


def validate_design(design):
    """The design block, mirroring the engine's own validation rule."""
    if not isinstance(design, dict):
        fail('INVALID_REQUEST', '/options/design', 'design must be an object')
    if set(design) - {'version', 'math_constants', 'typography', 'script_scale_percent',
                     'script_script_scale_percent', 'spacing', 'canvas', 'alt_text', 'structures',
                     'explorer', 'profile', 'line_breaking', 'display_overflow'}:
        fail('UNKNOWN_OPTION', '/options/design', 'unknown design field')
    if design.get('version') != 1:
        fail('INVALID_REQUEST', '/options/design/version', 'unsupported design version')
    if 'explorer' in design and not isinstance(design['explorer'], bool):
        fail('INVALID_REQUEST', '/options/design/explorer', 'explorer must be a boolean')
    if 'profile' in design and design['profile'] != 'mathjax':
        fail('INVALID_REQUEST', '/options/design/profile', 'unknown design profile')
    line_breaking = design.get('line_breaking')
    if 'line_breaking' in design:
        if not isinstance(line_breaking, dict):
            fail('INVALID_REQUEST', '/options/design/line_breaking',
                 'line_breaking must be an object')
        if set(line_breaking) - {'width_px', 'inline'}:
            fail('UNKNOWN_OPTION', '/options/design/line_breaking',
                 'unknown line_breaking field')
        if design.get('profile') != 'mathjax':
            fail('INVALID_REQUEST', '/options/design/line_breaking',
                 'line breaking requires the mathjax profile')
        if 'width_px' not in line_breaking:
            fail('INVALID_REQUEST', '/options/design/line_breaking/width_px',
                 'width_px is required')
        design_number(line_breaking['width_px'], '/options/design/line_breaking/width_px',
                      0, 100000, exclusive_low=True)
        if 'inline' in line_breaking and not isinstance(line_breaking['inline'], bool):
            fail('INVALID_REQUEST', '/options/design/line_breaking/inline',
                 'inline must be a boolean')
    if 'display_overflow' in design:
        overflow = design['display_overflow']
        if overflow not in ('overflow', 'scale', 'truncate', 'linebreak'):
            fail('INVALID_REQUEST', '/options/design/display_overflow',
                 'unknown display overflow policy')
        if overflow != 'overflow':
            if design.get('profile') != 'mathjax':
                fail('INVALID_REQUEST', '/options/design/display_overflow',
                     'the overflow policy requires the mathjax profile')
            if 'line_breaking' not in design:
                fail('INVALID_REQUEST', '/options/design/display_overflow',
                     'the overflow policy needs line_breaking.width_px')
    for name, em in design.get('math_constants', {}).items():
        path = '/options/design/math_constants/' + name
        if name not in DESIGN_CONSTANTS:
            fail('INVALID_REQUEST', path, 'unknown MATH constant')
        design_number(em, path, -8, 8)
    typography = design.get('typography', {})
    if not isinstance(typography, dict) or set(typography) - {'axis_height_em', 'capital_height_em', 'italic_slant_deg'}:
        fail('UNKNOWN_OPTION', '/options/design/typography', 'unknown typography field')
    if 'axis_height_em' in typography:
        if 'axis_height' in design.get('math_constants', {}):
            fail('INVALID_REQUEST', '/options/design/typography/axis_height_em',
                 'naming the alias and the constant together is a conflict')
        design_number(typography['axis_height_em'], '/options/design/typography/axis_height_em', -8, 8)
    for reserved in ('capital_height_em', 'italic_slant_deg'):
        if reserved in typography:
            fail('NOT_IMPLEMENTED', '/options/design/typography/' + reserved,
                 'reserved: no layout semantics yet')
    for field in ('script_scale_percent', 'script_script_scale_percent'):
        if field in design:
            value = design[field]
            if type(value) is not int or isinstance(value, bool) or not 1 <= value <= 100:
                fail('INVALID_REQUEST', '/options/design/' + field,
                     'the percentage must be an integer within 1..=100')
    spacing = design.get('spacing', {})
    if not isinstance(spacing, dict) or set(spacing) - {'profile', 'scale', 'thin_mu', 'medium_mu', 'thick_mu'}:
        fail('UNKNOWN_OPTION', '/options/design/spacing', 'unknown spacing field')
    if 'profile' in spacing and spacing['profile'] != 'iso-80000':
        fail('INVALID_REQUEST', '/options/design/spacing/profile', 'unknown spacing profile')
    if 'scale' in spacing:
        design_number(spacing['scale'], '/options/design/spacing/scale', 0, 100, exclusive_low=True)
    for klass in ('thin_mu', 'medium_mu', 'thick_mu'):
        if klass in spacing:
            design_number(spacing[klass], '/options/design/spacing/' + klass, -18, 18)
    canvas = design.get('canvas', {})
    if not isinstance(canvas, dict) or set(canvas) - {'padding_px', 'background'}:
        fail('UNKNOWN_OPTION', '/options/design/canvas', 'unknown canvas field')
    if 'padding_px' in canvas:
        design_number(canvas['padding_px'], '/options/design/canvas/padding_px', 0, 4096)
    background = canvas.get('background')
    if background is not None and (not isinstance(background, str)
                                   or re.fullmatch(r'#[0-9a-fA-F]{6}', background) is None):
        fail('INVALID_REQUEST', '/options/design/canvas/background', 'background must be #RRGGBB or null')
    if design.get('alt_text', 'none') not in ('none', 'mathml', 'latex', 'speech', 'speech-ssml'):
        fail('INVALID_REQUEST', '/options/design/alt_text', 'unknown alternative text syntax')
    structures = design.get('structures', {})
    if not isinstance(structures, dict) or set(structures) - {'big_operator', 'fraction', 'scripts',
                                                            'bracket', 'matrix', 'stack', 'group'}:
        fail('UNKNOWN_OPTION', '/options/design/structures', 'unknown structures field')
    stack = structures.get('stack', {})
    if not isinstance(stack, dict) or set(stack) - {'tight_layout'}:
        fail('UNKNOWN_OPTION', '/options/design/structures/stack', 'unknown stack field')
    if 'tight_layout' in stack and not isinstance(stack['tight_layout'], bool):
        fail('INVALID_REQUEST', '/options/design/structures/stack/tight_layout',
             'tight_layout must be a boolean')
    group = structures.get('group', {})
    if not isinstance(group, dict) or set(group) - {'adjustment_scale', 'nudge_x_em', 'nudge_y_em'}:
        fail('UNKNOWN_OPTION', '/options/design/structures/group', 'unknown group field')
    if 'adjustment_scale' in group:
        fail('NOT_IMPLEMENTED', '/options/design/structures/group/adjustment_scale',
             'reserved: an advance-only scale needs a model-level carrier')
    for nudge in ('nudge_x_em', 'nudge_y_em'):
        if nudge in group:
            design_number(group[nudge], '/options/design/structures/group/' + nudge, -8, 8)
    matrix = structures.get('matrix', {})
    matrix_fields = {'equal_row_heights', 'equal_column_widths', 'gap_outside_rows',
                     'gap_outside_columns', 'cell_alignment', 'row_gap_em', 'column_gap_em'}
    if not isinstance(matrix, dict) or set(matrix) - matrix_fields:
        fail('UNKNOWN_OPTION', '/options/design/structures/matrix', 'unknown matrix field')
    for flag_name in ('equal_row_heights', 'equal_column_widths', 'gap_outside_rows', 'gap_outside_columns'):
        if flag_name in matrix and not isinstance(matrix[flag_name], bool):
            fail('INVALID_REQUEST', '/options/design/structures/matrix/' + flag_name,
                 flag_name + ' must be a boolean')
    if 'cell_alignment' in matrix and matrix['cell_alignment'] not in ('left', 'center', 'right'):
        fail('INVALID_REQUEST', '/options/design/structures/matrix/cell_alignment',
             'alignment must be left, center or right')
    for gap_name in ('row_gap_em', 'column_gap_em'):
        if gap_name in matrix:
            design_number(matrix[gap_name], '/options/design/structures/matrix/' + gap_name, -8, 8)
    bracket = structures.get('bracket', {})
    if not isinstance(bracket, dict) or set(bracket) - {'extent', 'center_on_axis'}:
        fail('UNKNOWN_OPTION', '/options/design/structures/bracket', 'unknown bracket field')
    if 'extent' in bracket and bracket['extent'] != 'symmetric':
        fail('INVALID_REQUEST', '/options/design/structures/bracket/extent',
             'extent must be symmetric')
    if 'center_on_axis' in bracket and not isinstance(bracket['center_on_axis'], bool):
        fail('INVALID_REQUEST', '/options/design/structures/bracket/center_on_axis',
             'center_on_axis must be a boolean')
    scripts = structures.get('scripts', {})
    if not isinstance(scripts, dict) or set(scripts) - {'italic_kerning', 'align_outward'}:
        fail('UNKNOWN_OPTION', '/options/design/structures/scripts', 'unknown scripts field')
    for key in ('italic_kerning', 'align_outward'):
        if key in scripts and not isinstance(scripts[key], bool):
            fail('INVALID_REQUEST', '/options/design/structures/scripts/' + key, key + ' must be a boolean')
    fraction = structures.get('fraction', {})
    if not isinstance(fraction, dict) or set(fraction) - {'bar', 'numerator_alignment', 'denominator_alignment'}:
        fail('UNKNOWN_OPTION', '/options/design/structures/fraction', 'unknown fraction field')
    if 'bar' in fraction and not isinstance(fraction['bar'], bool):
        fail('INVALID_REQUEST', '/options/design/structures/fraction/bar', 'bar must be a boolean')
    for side in ('numerator_alignment', 'denominator_alignment'):
        if side in fraction and fraction[side] not in ('left', 'center', 'right'):
            fail('INVALID_REQUEST', '/options/design/structures/fraction/' + side,
                 'alignment must be left, center or right')
    big_operator = structures.get('big_operator', {})
    if not isinstance(big_operator, dict) or set(big_operator) - {'inline_limits', 'grow'}:
        fail('UNKNOWN_OPTION', '/options/design/structures/big_operator', 'unknown big_operator field')
    for key in ('inline_limits', 'grow'):
        if key in big_operator and not isinstance(big_operator[key], bool):
            fail('INVALID_REQUEST', '/options/design/structures/big_operator/' + key,
                 key + ' must be a boolean')


def validate_request(raw):
    value = decode(raw, LIMITS['request_bytes'])
    if isinstance(value, dict):
        for field, code in [('abi_version', 'UNSUPPORTED_ABI'), ('schema_version', 'UNSUPPORTED_SCHEMA')]:
            if field in value and (type(value[field]) is not int or value[field] != 1):
                fail(code, '/' + field, 'unsupported version')
        options = value.get('options', {})
        known = {'limits', 'font_size_px', 'display', 'color', 'fonts', 'fallback_order', 'design'}
        if isinstance(options, dict) and set(options) - known:
            fail('UNKNOWN_OPTION', '/options', 'unknown per-call option')
        if isinstance(options, dict) and 'design' in options:
            validate_design(options['design'])
    schema = json.loads((ROOT / 'request.schema.json').read_text())
    matches(value, schema, schema)
    options = value.get('options', {})
    limits = {**LIMITS, **options.get('limits', {})}
    # Apply caller reductions as well as immutable ceilings.
    decode(raw, limits['request_bytes'])
    depth_stack = [(value, 0)]
    while depth_stack:
        item, parent_depth = depth_stack.pop()
        if isinstance(item, (dict, list)):
            depth = parent_depth + 1
            if depth > limits['json_depth']:
                fail('RESOURCE_LIMIT', '/options/limits/json_depth', 'per-call JSON depth exceeded')
            depth_stack.extend((x, depth) for x in (item.values() if isinstance(item, dict) else item))
    if value['op'] == 'render' and value['output'] == 'png':
        fail('UNSUPPORTED_OUTPUT', '/output', 'PNG is unavailable in the core')
    if 'source' in value and len(value['source'].encode('utf-8')) > limits['source_bytes']:
        fail('RESOURCE_LIMIT', '/source', 'source byte limit exceeded')
    fonts = options.get('fonts', [])
    if len(fonts) > limits['font_count']:
        fail('RESOURCE_LIMIT', '/options/fonts', 'font count limit exceeded')
    ids, total = [], 0
    for index, font in enumerate(fonts):
        path = '/options/fonts/' + str(index)
        if font['id'] in ids:
            fail('INVALID_FONT', path + '/id', 'duplicate font resource id')
        ids.append(font['id'])
        try:
            data = base64.b64decode(font['bytes_base64'], validate=True)
        except (ValueError, base64.binascii.Error):
            fail('INVALID_FONT', path, 'invalid base64 font bytes')
        if base64.b64encode(data).decode('ascii') != font['bytes_base64']:
            fail('INVALID_FONT', path, 'noncanonical base64 font bytes')
        total += len(data)
        if len(data) > limits['font_bytes'] or total > limits['total_font_bytes']:
            fail('RESOURCE_LIMIT', path, 'font byte limit exceeded')
        if hashlib.sha256(data).hexdigest() != font['sha256']:
            fail('FONT_HASH_MISMATCH', path + '/sha256', 'font hash mismatch')
        # Fonts require Fontisan validation. A wire checker cannot prove font validity.
        if not data:
            fail('INVALID_FONT', path, 'empty font resource')
    order = options.get('fallback_order', [])
    if len(set(order)) != len(order) or set(order) != set(ids):
        fail('INVALID_FONT', '/options/fallback_order', 'fallback must list each font id exactly once')
    if value['op'] == 'render' and not fonts:
        fail('MISSING_FONT', '/options/fonts', 'rendering requires caller-provided fonts')
    pins = json.loads((ROOT / 'pins.json').read_text())
    if value['op'] == 'render':
        formula_contract_pin(value['formula_contract'], '/formula_contract', pins)
    if value['op'] == 'batch':
        if len(value['items']) > limits['batch_items']:
            fail('RESOURCE_LIMIT', '/items', 'batch item limit exceeded')
        for index, item in enumerate(value['items']):
            path = '/items/' + str(index)
            if item['op'] == 'render' and item['output'] == 'png':
                fail('UNSUPPORTED_OUTPUT', path + '/output', 'PNG is unavailable in the core')
            if item['op'] == 'parse' and len(item['source'].encode('utf-8')) > limits['source_bytes']:
                fail('RESOURCE_LIMIT', path + '/source', 'source byte limit exceeded')
            if item['op'] == 'render' and not fonts:
                fail('MISSING_FONT', '/options/fonts', 'rendering requires caller-provided fonts')
            if item['op'] == 'render':
                formula_contract_pin(item['formula_contract'], path + '/formula_contract', pins)
    if value['op'] == 'transform':
        path = '/mathml_syntax' if value['direction'] == 'syntax_to_formula' else '/formula'
        fail('UNPINNED_CONTRACT', path, 'the transform operation has no pinned contract')
    return value


def validate_response(raw):
    value = decode(raw, LIMITS['response_bytes'])
    schema = json.loads((ROOT / 'response.schema.json').read_text())
    matches(value, schema, schema)
    if value['ok']:
        pins = json.loads((ROOT / 'pins.json').read_text())

        def check_identities(result, base):
            # Every contract identity a result carries — the parse's and the
            # render receipt's — must be the pin.
            if 'model' in result:
                formula_contract_pin(result['formula_contract'], base + '/formula_contract', pins)
            if 'receipt' in result:
                formula_contract_pin(result['receipt']['formula_contract'], base + '/receipt/formula_contract', pins)

        check_identities(value['result'], '/result')
        for index, item in enumerate(value['result'].get('items', [])):
            if item['ok']:
                check_identities(item['result'], '/result/items/' + str(index) + '/result')
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('message', type=Path)
    parser.add_argument('--response', action='store_true')
    args = parser.parse_args()
    try:
        (validate_response if args.response else validate_request)(args.message.read_bytes())
    except Invalid as exc:
        print(json.dumps({'valid': False, 'code': exc.code, 'path': exc.path, 'message': str(exc)}))
        return 1
    except OSError as exc:
        print(json.dumps({'valid': False, 'code': 'IO_ERROR', 'message': str(exc)}))
        return 2
    print(json.dumps({'valid': True, 'scope': 'wire envelope and resource identity only; no engine execution'}))
    return 0


if __name__ == '__main__':
    sys.exit(main())
