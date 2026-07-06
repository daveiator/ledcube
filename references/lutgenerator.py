def get_point_id(x, y, z):
    # Custom Y-slice order
    y_order = [0, 4, 1, 5, 2, 6, 3, 7, 8, 12, 9, 13, 10, 14, 11, 15]
    size = 16  # Cube dimension

    # Map y to its position in the ID-ordering
    y_index = y_order.index(y)

    # Offset of the y-slice
    slice_offset = y_index * size * size  # 256 per slice

    # Snaking pattern in X/Z within each slice
    if x % 2 == 0:
        local_index = x * size + z
    else:
        local_index = x * size + (size - 1 - z)

    return slice_offset + local_index

# Initialize 4096-element array
id_array = [0] * 4096

# Fill the array using ZZZZYYYYXXXX as the index
for x in range(16):
    for y in range(16):
        for z in range(16):
            index = (z << 8) | (y << 4) | x  # ZZZZYYYYXXXX
            id_array[index] = get_point_id(x, y, z)

# Print the resulting array
print(id_array)