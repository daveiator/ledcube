#!/usr/bin/env python3
#-*- coding: utf-8 -*-


import RPi.GPIO as GPIO
import time
import os


def get_cpu_temperature():
    temp = os.popen("cat /sys/class/thermal/thermal_zone0/temp").readline()
    return float(temp) / 1000  # Convert to degrees Celsius

def calculate_fan_speed(temp):
    if temp < 40:
        return 25
    else:
        return (temp - 40) * 2 + 25

def main():
    GPIO.setmode(GPIO.BCM)

    pwm_pin = 18  # GPIO18 (Pin 12)
    GPIO.setup(pwm_pin, GPIO.OUT)
    pwm = GPIO.PWM(pwm_pin, 10000)  # 25kHz frequency
    pwm.start(0)  # Start PWM with 0% duty cycle (fan off)
    
    try:
        while True:
            temp = get_cpu_temperature()
            fan_speed = calculate_fan_speed(temp)
            print(f"CPU Temperature: {temp}°C, Setting fan speed to {fan_speed}%")
            pwm.ChangeDutyCycle(fan_speed)
            time.sleep(5)

    except KeyboardInterrupt:
        pass

    pwm.stop()
    GPIO.cleanup()

if __name__ == '__main__':
    main()