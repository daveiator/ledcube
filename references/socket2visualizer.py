import math
import os
import socket
import sys
import threading
import time

import pygame

FRAME_SIZE = 16 * 16 * 16 * 3
CUBE_SIZE = 16


def get_point_id(x, y, z):
    y_order = [0, 4, 1, 5, 2, 6, 3, 7, 8, 12, 9, 13, 10, 14, 11, 15]
    size = CUBE_SIZE

    y_index = y_order.index(y)
    slice_offset = y_index * size * size

    if x % 2 == 0:
        local_index = x * size + z
    else:
        local_index = x * size + (size - 1 - z)

    return slice_offset + local_index


def make_id_array():
    id_array = [0] * (CUBE_SIZE ** 3)
    for x in range(CUBE_SIZE):
        for y in range(CUBE_SIZE):
            for z in range(CUBE_SIZE):
                index = (z << 8) | (y << 4) | x
                id_array[index] = get_point_id(x, y, z)
    return id_array


def project(x, y, z, angle_x, angle_y, scale, offset):
    cos_y = math.cos(angle_y)
    sin_y = math.sin(angle_y)
    dx = x * cos_y - y * sin_y
    dy = x * sin_y + y * cos_y

    cos_x = math.cos(angle_x)
    sin_x = math.sin(angle_x)
    dz = z * cos_x - dy * sin_x
    dy = z * sin_x + dy * cos_x

    factor = scale / (dy + 50)
    px = dx * factor + offset[0]
    py = -dz * factor + offset[1]

    return int(px), int(py)


def recv_exact(sock, size):
    buffer = bytearray()
    while len(buffer) < size:
        chunk = sock.recv(size - len(buffer))
        if not chunk:
            raise ConnectionError("socket closed")
        buffer.extend(chunk)
    return bytes(buffer)


class UnixFrameReceiver:
    def __init__(self, socket_path):
        self.socket_path = socket_path
        self.lock = threading.Lock()
        self.frame = bytearray(FRAME_SIZE)
        self.connected = False
        self.stop_requested = False
        self.listener = None
        self.thread = threading.Thread(target=self._run, daemon=True)
        self.thread.start()

    def _run(self):
        if os.path.exists(self.socket_path):
            os.remove(self.socket_path)

        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
            self.listener = listener
            listener.bind(self.socket_path)
            listener.listen(1)
            while not self.stop_requested:
                try:
                    conn, _ = listener.accept()
                    with conn:
                        self.connected = True
                        while not self.stop_requested:
                            frame = recv_exact(conn, FRAME_SIZE)
                            with self.lock:
                                self.frame[:] = frame
                except ConnectionError:
                    self.connected = False
                except Exception:
                    self.connected = False
                    if self.stop_requested:
                        break
                    time.sleep(0.5)

    def get_frame(self):
        with self.lock:
            return bytes(self.frame)

    def stop(self):
        self.stop_requested = True
        if self.listener:
            try:
                self.listener.close()
            except Exception:
                pass
        self.thread.join(timeout=2.0)
        if os.path.exists(self.socket_path):
            try:
                os.remove(self.socket_path)
            except Exception:
                pass


def draw_scene_axes(screen, angle_x, angle_y, scale, offset, font):
    axis_length = 5
    axis_origin = (-10, -10, -10)
    axes = {
        "X": (axis_origin, (axis_origin[0] + axis_length, axis_origin[1], axis_origin[2])),
        "Y": (axis_origin, (axis_origin[0], axis_origin[1] + axis_length, axis_origin[2])),
        "Z": (axis_origin, (axis_origin[0], axis_origin[1], axis_origin[2] + axis_length)),
    }
    colors = {"X": (255, 0, 0), "Y": (0, 255, 0), "Z": (0, 128, 255)}

    for axis, (start, end) in axes.items():
        p1 = project(*start, angle_x, angle_y, scale, offset)
        p2 = project(*end, angle_x, angle_y, scale, offset)
        pygame.draw.line(screen, colors[axis], p1, p2, 3)
        label_pos = (p2[0] + 5, p2[1] - 5)
        screen.blit(font.render(axis, True, colors[axis]), label_pos)


def main():
    if len(sys.argv) < 2:
        print("Usage: python socket2visualizer.py /path/to/unix_socket")
        sys.exit(1)

    socket_path = sys.argv[1]
    id_array = make_id_array()

    pygame.init()
    screen = pygame.display.set_mode((1000, 1000))
    pygame.display.set_caption("3D Cube Socket Visualizer")
    clock = pygame.time.Clock()
    font = pygame.font.SysFont("consolas", 12)
    font_small = pygame.font.SysFont("consolas", 10)

    angle_x = 0.5
    angle_y = 0.5
    scale = 400
    offset = [500, 500]
    dragging = False
    last_mouse_pos = (0, 0)

    color_mode = "rgb"
    show_ids = "FALSE"
    draw_lines = False

    points = []
    for x in range(CUBE_SIZE):
        for y in range(CUBE_SIZE):
            for z in range(CUBE_SIZE):
                index = (z << 8) | (y << 4) | x
                unique_id = id_array[index]
                points.append(((x - 8, y - 8, z - 8), (x, y, z), unique_id, index))

    receiver = UnixFrameReceiver(socket_path)
    running = True
    while running:
        screen.fill((0, 0, 0))
        mouse_x, mouse_y = pygame.mouse.get_pos()
        frame = receiver.get_frame()

        for event in pygame.event.get():
            if event.type == pygame.QUIT or (event.type == pygame.KEYDOWN and event.key == pygame.K_ESCAPE):
                running = False
            elif event.type == pygame.MOUSEBUTTONDOWN:
                if event.button == 1:
                    dragging = True
                    last_mouse_pos = pygame.mouse.get_pos()
                elif event.button == 4:
                    scale = min(scale + 20, 2000)
                elif event.button == 5:
                    scale = max(scale - 20, 50)
            elif event.type == pygame.MOUSEBUTTONUP:
                if event.button == 1:
                    dragging = False
            elif event.type == pygame.MOUSEMOTION and dragging:
                mx, my = pygame.mouse.get_pos()
                dx = mx - last_mouse_pos[0]
                dy = my - last_mouse_pos[1]
                last_mouse_pos = (mx, my)
                angle_y += dx * 0.01
                angle_x += dy * 0.01
            elif event.type == pygame.KEYDOWN:
                if event.key == pygame.K_t:
                    color_mode = "chase" if color_mode == "rgb" else "rgb"
                elif event.key == pygame.K_u:
                    if show_ids == "FALSE":
                        show_ids = "RGB"
                    elif show_ids == "RGB":
                        show_ids = "WHITE"
                    else:
                        show_ids = "FALSE"
                elif event.key == pygame.K_l:
                    draw_lines = not draw_lines

        keys = pygame.key.get_pressed()
        if keys[pygame.K_LEFT]:
            angle_y -= 0.05
        if keys[pygame.K_RIGHT]:
            angle_y += 0.05
        if keys[pygame.K_UP]:
            angle_x -= 0.05
        if keys[pygame.K_DOWN]:
            angle_x += 0.05

        if draw_lines:
            sorted_points = sorted(points, key=lambda p: p[2])
            for i in range(len(sorted_points) - 1):
                (dx1, dy1, dz1), _, _, _ = sorted_points[i]
                (dx2, dy2, dz2), _, _, _ = sorted_points[i + 1]
                p1 = project(dx1, dy1, dz1, angle_x, angle_y, scale, offset)
                p2 = project(dx2, dy2, dz2, angle_x, angle_y, scale, offset)
                pygame.draw.line(screen, (75, 75, 75), p1, p2, 1)

        hover_label = None
        closest_dist = float("inf")
        chase_head = 0
        chase_tail = 0
        time_counter = pygame.time.get_ticks() * 0.001
        if color_mode != "rgb":
            chase_head = int((time_counter * 50) % (CUBE_SIZE ** 3))
            chase_tail = (chase_head - 256) % (CUBE_SIZE ** 3)

        for (dx, dy, dz), (x, y, z), uid, index in points:
            px, py = project(dx, dy, dz, angle_x, angle_y, scale, offset)
            dist = math.hypot(px - mouse_x, py - mouse_y)
            if dist < 10 and dist < closest_dist:
                hover_label = (px, py, x, y, z, uid)
                closest_dist = dist

            base_color = tuple(frame[index * 3 : index * 3 + 3])
            if color_mode == "rgb":
                color = base_color
            else:
                if chase_tail < chase_head:
                    active = chase_tail <= uid <= chase_head
                else:
                    active = uid >= chase_tail or uid <= chase_head
                if active:
                    color = base_color
                else:
                    color = (30, 30, 30)

            pygame.draw.circle(screen, color, (px, py), 3)
            if show_ids != "FALSE":
                label_color = (100, 100, 100) if show_ids == "WHITE" else color
                screen.blit(font_small.render(str(uid), True, label_color), (px + 5, py - 5))

        if hover_label:
            px, py, x, y, z, uid = hover_label
            screen.blit(font.render(f"({x},{y},{z}) : {uid}", True, (255, 255, 255)), (px + 8, py - 8))

        draw_scene_axes(screen, angle_x, angle_y, scale, offset, font)

        status = "Connected" if receiver.connected else "Disconnected"
        screen.blit(font.render(f"[T] Mode: {color_mode.upper()}  [U] IDs: {show_ids}  [L] Lines: {draw_lines}", True, (200, 200, 200)), (10, 30))
        screen.blit(font.render(f"Socket: {socket_path} ({status})", True, (200, 200, 200)), (10, 50))

        pygame.display.flip()
        clock.tick(60)

    receiver.stop()
    pygame.quit()
    sys.exit(0)


if __name__ == "__main__":
    main()
