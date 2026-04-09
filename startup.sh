#!/bin/bash

@echo off

# Start fan_controller
/home/cube/ledcube/fan_controller.py &

# Start socket2tpm
/home/cube/ledcube/target/release/socket2tpm /tmp/led.sock /dev/ttyACM0 &

# Sleep for 5 seconds
sleep 5

# Start tpmnet2socket
/home/cube/ledcube/target/release/tpmnet2socket /tmp/led.sock &